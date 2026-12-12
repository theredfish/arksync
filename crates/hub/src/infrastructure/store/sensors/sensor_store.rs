// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use sqlx::PgExecutor;

use super::{sensor_kind_as_str, SensorRecord};
use crate::domain::{PluggedSensor, Sensor, SensorId};
use arksync_knot::domain::KnotId;
use arksync_sensor::infrastructure::events::SensorConnectionMetadata;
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
            if database_error.constraint() == Some("sensors_station_knot_device_uid_unique") {
                return SensorStoreError::AlreadyExists;
            }
        }

        SensorStoreError::Database(err)
    }
}

pub async fn list_sensors(executor: impl PgExecutor<'_>) -> Result<Vec<Sensor>, SensorStoreError> {
    let sensors = sqlx::query_as::<_, SensorRecord>(
        r#"
        select
            id,
            station_knot_id,
            device_uid,
            display_name,
            kind::text as sensor_kind,
            driver::text as driver,
            protocol::text as protocol,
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

    Ok(sensors.into_iter().map(Sensor::from).collect())
}

pub async fn sensor_by_id(
    executor: impl PgExecutor<'_>,
    sensor_id: SensorId,
) -> Result<Sensor, SensorStoreError> {
    let sensor = sqlx::query_as::<_, SensorRecord>(
        r#"
        select
            id,
            station_knot_id,
            device_uid,
            display_name,
            kind::text as sensor_kind,
            driver::text as driver,
            protocol::text as protocol,
            connection,
            firmware,
            measurement_interval_ms
        from sensors
        where id = $1
            and deleted_at is null
        "#,
    )
    .bind(sensor_id.uuid_v4())
    .fetch_optional(executor)
    .await?;

    sensor.map(Sensor::from).ok_or(SensorStoreError::NotFound)
}

pub async fn sensor_by_device_uid(
    executor: impl PgExecutor<'_>,
    device_uid: &str,
) -> Result<Sensor, SensorStoreError> {
    let sensor = sqlx::query_as::<_, SensorRecord>(
        r#"
        select
            id,
            station_knot_id,
            device_uid,
            display_name,
            kind::text as sensor_kind,
            driver::text as driver,
            protocol::text as protocol,
            connection,
            firmware,
            measurement_interval_ms
        from sensors
        where device_uid = $1
            and deleted_at is null
        order by last_activity_at desc
        limit 1
        "#,
    )
    .bind(device_uid)
    .fetch_optional(executor)
    .await?;

    sensor.map(Sensor::from).ok_or(SensorStoreError::NotFound)
}

pub async fn sensor_by_station_knot_id_and_device_uid(
    executor: impl PgExecutor<'_>,
    station_knot_id: KnotId,
    device_uid: &str,
) -> Result<Sensor, SensorStoreError> {
    let sensor = sqlx::query_as::<_, SensorRecord>(
        r#"
        select
            id,
            station_knot_id,
            device_uid,
            display_name,
            kind::text as sensor_kind,
            driver::text as driver,
            protocol::text as protocol,
            connection,
            firmware,
            measurement_interval_ms
        from sensors
        where station_knot_id = $1
            and device_uid = $2
            and deleted_at is null
        "#,
    )
    .bind(station_knot_id.uuid_v4())
    .bind(device_uid)
    .fetch_optional(executor)
    .await?;

    sensor.map(Sensor::from).ok_or(SensorStoreError::NotFound)
}

pub async fn insert_sensor(
    executor: impl PgExecutor<'_>,
    sensor: &PluggedSensor,
) -> Result<Sensor, SensorStoreError> {
    let inserted = sqlx::query_as::<_, SensorRecord>(
        r#"
        insert into sensors (
            station_knot_id,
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
            $3::sensor_kind,
            'atlas_scientific_ezo',
            $4::sensor_protocol,
            $5,
            $6,
            $7,
            'active',
            'measurement_received',
            now()
        )
        returning
            id,
            station_knot_id,
            device_uid,
            display_name,
            kind::text as sensor_kind,
            driver::text as driver,
            protocol::text as protocol,
            connection,
            firmware,
            measurement_interval_ms
        "#,
    )
    .bind(sensor.station_knot_id.uuid_v4())
    .bind(sensor.device_uid.as_ref())
    .bind(sensor_kind_as_str(sensor.kind))
    .bind(sensor_protocol_as_str(&sensor.connection))
    .bind(sqlx::types::Json(&sensor.connection))
    .bind(sensor.firmware)
    .bind(sensor.measurement_interval_ms)
    .fetch_one(executor)
    .await?;

    Ok(inserted.into())
}

fn sensor_protocol_as_str(connection: &SensorConnectionMetadata) -> &'static str {
    match connection {
        SensorConnectionMetadata::Uart(_) => "uart",
        SensorConnectionMetadata::I2c { .. } => "i2c",
    }
}
