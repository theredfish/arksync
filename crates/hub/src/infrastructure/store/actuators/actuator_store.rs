// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use sqlx::PgExecutor;

use super::actuator_definitions::ActuatorRecord;
use crate::domain::{Actuator, ActuatorId, ActuatorRule, RelayActuator, SensorId};
use arksync_knot::domain::KnotId;
use arksync_utils::uuid::Uuid;

#[arksync_macros::error]
pub enum ActuatorStoreError {
    NotFound,
    AlreadyExists,
    #[from(skip)]
    InvalidGpioPin(Uuid),
    #[from(skip)]
    Database(sqlx::Error),
}

impl From<sqlx::Error> for ActuatorStoreError {
    fn from(err: sqlx::Error) -> Self {
        if let sqlx::Error::Database(db_err) = &err {
            if db_err.is_unique_violation() {
                return Self::AlreadyExists;
            }
        }

        Self::Database(err)
    }
}

pub async fn list_actuators(
    executor: impl PgExecutor<'_>,
) -> Result<Vec<Actuator>, ActuatorStoreError> {
    let actuators = sqlx::query_as::<_, ActuatorRecord>(
        r#"
        select
            id,
            station_knot_id,
            device_uid,
            display_name,
            kind,
            backend,
            protocol,
            config_version,
            enabled,
            gpio_pin,
            pin_scheme,
            active_low,
            channels,
            model
        from actuators
        where deleted_at is null
        "#,
    )
    .fetch_all(executor)
    .await?;

    actuators.into_iter().map(Actuator::try_from).collect()
}

pub async fn list_actuators_by_station_knot_id(
    executor: impl PgExecutor<'_>,
    station_knot_id: KnotId,
) -> Result<Vec<Actuator>, ActuatorStoreError> {
    let actuators = sqlx::query_as::<_, ActuatorRecord>(
        r#"
        select
            id,
            station_knot_id,
            device_uid,
            display_name,
            kind,
            backend,
            protocol,
            config_version,
            enabled,
            gpio_pin,
            pin_scheme,
            active_low,
            channels,
            model
        from actuators
        where station_knot_id = $1
            and deleted_at is null
        "#,
    )
    .bind(station_knot_id.uuid_v4())
    .fetch_all(executor)
    .await?;

    actuators.into_iter().map(Actuator::try_from).collect()
}

pub async fn actuator_by_station_knot_id_and_device_uid(
    executor: impl PgExecutor<'_>,
    station_knot_id: KnotId,
    device_uid: &str,
) -> Result<Actuator, ActuatorStoreError> {
    let actuator = sqlx::query_as::<_, ActuatorRecord>(
        r#"
        select
            id,
            station_knot_id,
            device_uid,
            display_name,
            kind,
            backend,
            protocol,
            config_version,
            enabled,
            gpio_pin,
            pin_scheme,
            active_low,
            channels,
            model
        from actuators
        where station_knot_id = $1
            and device_uid = $2
            and deleted_at is null
        "#,
    )
    .bind(station_knot_id.uuid_v4())
    .bind(device_uid)
    .fetch_optional(executor)
    .await?;

    actuator.ok_or(ActuatorStoreError::NotFound)?.try_into()
}

pub async fn insert_relay_actuator(
    executor: impl PgExecutor<'_>,
    actuator: &RelayActuator,
) -> Result<Actuator, ActuatorStoreError> {
    let inserted = sqlx::query_as::<_, ActuatorRecord>(
        r#"
        insert into actuators (
            station_knot_id,
            device_uid,
            display_name,
            kind,
            backend,
            protocol,
            config_version,
            enabled,
            gpio_pin,
            pin_scheme,
            active_low,
            channels,
            model
        )
        values (
            $1,
            $2,
            $3,
            'relay',
            $4,
            'gpio',
            $5,
            $6,
            $7,
            $8,
            $9,
            $10,
            $11
        )
        returning
            id,
            station_knot_id,
            device_uid,
            display_name,
            kind,
            backend,
            protocol,
            config_version,
            enabled,
            gpio_pin,
            pin_scheme,
            active_low,
            channels,
            model
        "#,
    )
    .bind(actuator.station_knot_id.uuid_v4())
    .bind(&actuator.device_uid)
    .bind(&actuator.display_name)
    .bind(actuator.backend)
    .bind(actuator.config_version)
    .bind(actuator.enabled)
    .bind(i32::from(actuator.connection.pin))
    .bind(&actuator.connection.pin_scheme)
    .bind(actuator.connection.active_low)
    .bind(actuator.channels)
    .bind(&actuator.model)
    .fetch_one(executor)
    .await?;

    inserted.try_into()
}

pub async fn update_actuator_runtime_status(
    executor: impl PgExecutor<'_>,
    station_knot_id: KnotId,
    actuator_id: ActuatorId,
    config_version: i64,
    enabled: bool,
) -> Result<(), ActuatorStoreError> {
    let result = sqlx::query(
        r#"
        update actuators
        set status = case
                when $4 then 'active'::actuator_status
                else 'disabled'::actuator_status
            end
        where station_knot_id = $1 and id = $2
            and config_version = $3 and deleted_at is null
        "#,
    )
    .bind(station_knot_id.uuid_v4())
    .bind(actuator_id.uuid_v4())
    .bind(config_version)
    .bind(enabled)
    .execute(executor)
    .await?;

    if result.rows_affected() == 0 {
        return Err(ActuatorStoreError::NotFound);
    }

    Ok(())
}

pub async fn list_actuator_rules_by_actuator_ids(
    executor: impl PgExecutor<'_>,
    actuator_ids: &[ActuatorId],
) -> Result<Vec<ActuatorRule>, ActuatorStoreError> {
    if actuator_ids.is_empty() {
        return Ok(Vec::new());
    }

    let rules = sqlx::query_as(
        r#"
        select
            id,
            actuator_id,
            sensor_id,
            name,
            config_version,
            enabled,
            threshold,
            active_when_matched,
            active_when_unmatched
        from actuator_rules
        where actuator_id = any($1)
            and deleted_at is null
        order by created_at asc
        "#,
    )
    .bind(
        actuator_ids
            .iter()
            .map(ActuatorId::uuid_v4)
            .collect::<Vec<_>>(),
    )
    .fetch_all(executor)
    .await?;

    Ok(rules)
}

pub async fn actuator_rule_by_actuator_sensor_name(
    executor: impl PgExecutor<'_>,
    actuator_id: ActuatorId,
    sensor_id: SensorId,
    name: &str,
) -> Result<ActuatorRule, ActuatorStoreError> {
    let rule = sqlx::query_as(
        r#"
        select
            id,
            actuator_id,
            sensor_id,
            name,
            config_version,
            enabled,
            threshold,
            active_when_matched,
            active_when_unmatched
        from actuator_rules
        where actuator_id = $1
            and sensor_id = $2
            and name = $3
            and deleted_at is null
        "#,
    )
    .bind(actuator_id.uuid_v4())
    .bind(sensor_id.uuid_v4())
    .bind(name)
    .fetch_optional(executor)
    .await?;

    rule.ok_or(ActuatorStoreError::NotFound)
}

pub async fn insert_actuator_rule(
    executor: impl PgExecutor<'_>,
    rule: &ActuatorRule,
) -> Result<ActuatorRule, ActuatorStoreError> {
    let inserted = sqlx::query_as(
        r#"
        insert into actuator_rules (
            id,
            actuator_id,
            sensor_id,
            name,
            config_version,
            enabled,
            threshold,
            active_when_matched,
            active_when_unmatched
        )
        values ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        returning
            id,
            actuator_id,
            sensor_id,
            name,
            config_version,
            enabled,
            threshold,
            active_when_matched,
            active_when_unmatched
        "#,
    )
    .bind(rule.id)
    .bind(rule.actuator_id.uuid_v4())
    .bind(rule.sensor_id.uuid_v4())
    .bind(&rule.name)
    .bind(rule.config_version)
    .bind(rule.enabled)
    .bind(rule.threshold)
    .bind(rule.active_when_matched)
    .bind(rule.active_when_unmatched)
    .fetch_one(executor)
    .await?;

    Ok(inserted)
}
