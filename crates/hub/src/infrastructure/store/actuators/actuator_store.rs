// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use sqlx::PgExecutor;

use super::actuator_definitions::ActuatorRecord;
use crate::domain::{
    Actuator, ActuatorId, ActuatorKind, ActuatorProtocol, ActuatorRule, RelayActuator, SensorId,
};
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
    let actuators = sqlx::query_as!(
        ActuatorRecord,
        r#"
        select
            id,
            knot_id,
            device_uid,
            display_name,
            kind as "kind: _",
            backend as "backend: _",
            protocol as "protocol: _",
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

pub async fn list_actuators_by_knot_id(
    executor: impl PgExecutor<'_>,
    knot_id: KnotId,
) -> Result<Vec<Actuator>, ActuatorStoreError> {
    let actuators = sqlx::query_as!(
        ActuatorRecord,
        r#"
        select
            id,
            knot_id,
            device_uid,
            display_name,
            kind as "kind: _",
            backend as "backend: _",
            protocol as "protocol: _",
            config_version,
            enabled,
            gpio_pin,
            pin_scheme,
            active_low,
            channels,
            model
        from actuators
        where knot_id = $1
            and deleted_at is null
        "#,
        knot_id.uuid_v4(),
    )
    .fetch_all(executor)
    .await?;

    actuators.into_iter().map(Actuator::try_from).collect()
}

pub async fn actuator_by_knot_id_and_device_uid(
    executor: impl PgExecutor<'_>,
    knot_id: KnotId,
    device_uid: &str,
) -> Result<Actuator, ActuatorStoreError> {
    let actuator = sqlx::query_as!(
        ActuatorRecord,
        r#"
        select
            id,
            knot_id,
            device_uid,
            display_name,
            kind as "kind: _",
            backend as "backend: _",
            protocol as "protocol: _",
            config_version,
            enabled,
            gpio_pin,
            pin_scheme,
            active_low,
            channels,
            model
        from actuators
        where knot_id = $1
            and device_uid = $2
            and deleted_at is null
        "#,
        knot_id.uuid_v4(),
        device_uid,
    )
    .fetch_optional(executor)
    .await?;

    actuator.ok_or(ActuatorStoreError::NotFound)?.try_into()
}

pub async fn insert_relay_actuator(
    executor: impl PgExecutor<'_>,
    actuator: &RelayActuator,
) -> Result<Actuator, ActuatorStoreError> {
    let inserted = sqlx::query_as!(
        ActuatorRecord,
        r#"
        insert into actuators (
            knot_id,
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
        values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
        returning
            id,
            knot_id,
            device_uid,
            display_name,
            kind as "kind: _",
            backend as "backend: _",
            protocol as "protocol: _",
            config_version,
            enabled,
            gpio_pin,
            pin_scheme,
            active_low,
            channels,
            model
        "#,
        actuator.knot_id.uuid_v4(),
        &actuator.device_uid,
        actuator.display_name.as_deref(),
        ActuatorKind::Relay as _,
        actuator.backend as _,
        ActuatorProtocol::Gpio as _,
        actuator.config_version,
        actuator.enabled,
        i32::from(actuator.connection.pin),
        actuator.connection.pin_scheme.as_deref(),
        actuator.connection.active_low,
        actuator.channels,
        actuator.model.as_deref(),
    )
    .fetch_one(executor)
    .await?;

    inserted.try_into()
}

pub async fn update_actuator_runtime_status(
    executor: impl PgExecutor<'_>,
    knot_id: KnotId,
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
        where knot_id = $1 and id = $2
            and config_version = $3 and deleted_at is null
        "#,
    )
    .bind(knot_id.uuid_v4())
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

    let ids = actuator_ids
        .iter()
        .map(ActuatorId::uuid_v4)
        .collect::<Vec<_>>();
    let rules = sqlx::query_as!(
        ActuatorRule,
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
        &ids[..],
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
    let rule = sqlx::query_as!(
        ActuatorRule,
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
        actuator_id.uuid_v4(),
        sensor_id.uuid_v4(),
        name,
    )
    .fetch_optional(executor)
    .await?;

    rule.ok_or(ActuatorStoreError::NotFound)
}

pub async fn insert_actuator_rule(
    executor: impl PgExecutor<'_>,
    rule: &ActuatorRule,
) -> Result<ActuatorRule, ActuatorStoreError> {
    let inserted = sqlx::query_as!(
        ActuatorRule,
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
        rule.id.uuid_v4(),
        rule.actuator_id.uuid_v4(),
        rule.sensor_id.uuid_v4(),
        &rule.name,
        rule.config_version,
        rule.enabled,
        rule.threshold,
        rule.active_when_matched,
        rule.active_when_unmatched,
    )
    .fetch_one(executor)
    .await?;

    Ok(inserted)
}
