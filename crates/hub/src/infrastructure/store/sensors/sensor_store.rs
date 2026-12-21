// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use sqlx::PgExecutor;

use crate::domain::{PluggedSensor, Sensor, SensorDriver, SensorId, SensorProtocol};
use arksync_knot::domain::KnotId;
use arksync_protocol::knot::KnotSensorBinding;
use derive_more::Display;

#[derive(Debug, Display)]
pub enum SensorStoreError {
    #[display("sensor not found")]
    NotFound,
    #[display("sensor already exists")]
    AlreadyExists,
    #[display("sensor database error")]
    Database(sqlx::Error),
}

impl std::error::Error for SensorStoreError {}

impl From<sqlx::Error> for SensorStoreError {
    fn from(err: sqlx::Error) -> Self {
        if let sqlx::Error::Database(database_error) = &err {
            if database_error.constraint() == Some("sensors_knot_device_uid_unique") {
                return SensorStoreError::AlreadyExists;
            }
        }

        SensorStoreError::Database(err)
    }
}

pub async fn list_sensors(executor: impl PgExecutor<'_>) -> Result<Vec<Sensor>, SensorStoreError> {
    let sensors = sqlx::query_as!(
        Sensor,
        r#"
        select
            id,
            knot_id,
            device_uid,
            display_name,
            kind as "kind: _",
            driver as "driver: _",
            protocol as "protocol: _",
            connection,
            firmware,
            measurement_interval_ms
        from sensors
        where deleted_at is null
        order by created_at asc
        "#,
    )
    .fetch_all(executor)
    .await?;

    Ok(sensors)
}

pub async fn list_sensor_bindings(
    executor: impl PgExecutor<'_>,
    knot_id: KnotId,
) -> Result<Vec<KnotSensorBinding>, SensorStoreError> {
    let bindings = sqlx::query_as!(
        KnotSensorBinding,
        r#"
        select id as sensor_id, device_uid
        from sensors
        where knot_id = $1 and deleted_at is null
        order by created_at asc
        "#,
        knot_id.uuid_v4(),
    )
    .fetch_all(executor)
    .await?;

    Ok(bindings)
}

pub async fn sensor_by_id(
    executor: impl PgExecutor<'_>,
    sensor_id: SensorId,
) -> Result<Sensor, SensorStoreError> {
    let sensor = sqlx::query_as!(
        Sensor,
        r#"
        select
            id,
            knot_id,
            device_uid,
            display_name,
            kind as "kind: _",
            driver as "driver: _",
            protocol as "protocol: _",
            connection,
            firmware,
            measurement_interval_ms
        from sensors
        where id = $1
            and deleted_at is null
        "#,
        sensor_id.uuid_v4(),
    )
    .fetch_optional(executor)
    .await?;

    sensor.ok_or(SensorStoreError::NotFound)
}

pub async fn sensor_by_device_uid(
    executor: impl PgExecutor<'_>,
    device_uid: &str,
) -> Result<Sensor, SensorStoreError> {
    let sensor = sqlx::query_as!(
        Sensor,
        r#"
        select
            id,
            knot_id,
            device_uid,
            display_name,
            kind as "kind: _",
            driver as "driver: _",
            protocol as "protocol: _",
            connection,
            firmware,
            measurement_interval_ms
        from sensors
        where device_uid = $1
            and deleted_at is null
        order by last_activity_at desc
        limit 1
        "#,
        device_uid,
    )
    .fetch_optional(executor)
    .await?;

    sensor.ok_or(SensorStoreError::NotFound)
}

pub async fn sensor_by_knot_id_and_device_uid(
    executor: impl PgExecutor<'_>,
    knot_id: KnotId,
    device_uid: &str,
) -> Result<Sensor, SensorStoreError> {
    let sensor = sqlx::query_as!(
        Sensor,
        r#"
        select
            id,
            knot_id,
            device_uid,
            display_name,
            kind as "kind: _",
            driver as "driver: _",
            protocol as "protocol: _",
            connection,
            firmware,
            measurement_interval_ms
        from sensors
        where knot_id = $1
            and device_uid = $2
            and deleted_at is null
        "#,
        knot_id.uuid_v4(),
        device_uid,
    )
    .fetch_optional(executor)
    .await?;

    sensor.ok_or(SensorStoreError::NotFound)
}

pub async fn insert_sensor(
    executor: impl PgExecutor<'_>,
    sensor: &PluggedSensor,
) -> Result<Sensor, SensorStoreError> {
    let inserted = sqlx::query_as!(
        Sensor,
        r#"
        insert into sensors (
            knot_id,
            device_uid,
            kind,
            driver,
            protocol,
            connection,
            firmware,
            measurement_interval_ms,
            status,
            state_reason,
            last_activity_at
        )
        values (
            $1,
            $2,
            $3,
            $4,
            $5,
            $6,
            $7,
            $8,
            'active',
            'measurement_received',
            now()
        )
        returning
            id,
            knot_id,
            device_uid,
            display_name,
            kind as "kind: _",
            driver as "driver: _",
            protocol as "protocol: _",
            connection,
            firmware,
            measurement_interval_ms
        "#,
        sensor.knot_id.uuid_v4(),
        sensor.device_uid.as_ref(),
        sensor.kind as _,
        SensorDriver::AtlasScientificEzo as _,
        SensorProtocol::from(&sensor.connection) as _,
        sqlx::types::Json(&sensor.connection) as _,
        sensor.firmware,
        sensor.measurement_interval_ms,
    )
    .fetch_one(executor)
    .await?;

    Ok(inserted)
}
