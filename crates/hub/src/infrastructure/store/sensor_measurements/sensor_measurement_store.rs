// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use sqlx::PgExecutor;

use super::sensor_measurement_definitions::{SensorMeasurementRecord, StoredUnit};
use crate::domain::{SensorId, SensorMeasurement, SensorMeasurementPoint};
use arksync_event_router::EventId;
use arksync_knot::domain::KnotEventSource;
use chrono::{DateTime, Utc};

#[arksync_macros::error]
pub enum SensorMeasurementStoreError {
    Database(sqlx::Error),
}

pub async fn insert_sensor_measurement(
    executor: impl PgExecutor<'_>,
    event_id: EventId,
    measurement: &SensorMeasurement,
) -> Result<(), SensorMeasurementStoreError> {
    let KnotEventSource::Knot { hub_id, knot_id } = measurement.source;
    sqlx::query(
        r#"
        insert into sensor_measurements (
            event_id,
            source_parent_hub_id,
            source_knot_id,
            sensor_id,
            sensor_kind,
            unit,
            value,
            measured_at,
            received_at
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
            $9
        )
        "#,
    )
    .bind(event_id.uuid_v4())
    .bind(hub_id.uuid_v4())
    .bind(knot_id.uuid_v4())
    .bind(measurement.sensor_id.uuid_v4())
    .bind(measurement.kind)
    .bind(measurement.unit.as_str())
    .bind(measurement.value)
    .bind(measurement.measured_at)
    .bind(measurement.received_at)
    .execute(executor)
    .await?;

    Ok(())
}

pub async fn list_sensor_measurement_points(
    executor: impl PgExecutor<'_>,
    sensor_id: SensorId,
    window_start: DateTime<Utc>,
    window_end: DateTime<Utc>,
    limit: i64,
) -> Result<Vec<SensorMeasurementPoint>, SensorMeasurementStoreError> {
    let points = sqlx::query_as!(
        SensorMeasurementPoint,
        r#"
        select measured_at, value, unit as "unit: StoredUnit"
        from (
            select measured_at, value, unit
            from sensor_measurements
            where sensor_id = $1
                and measured_at between $2 and $3
            order by measured_at desc
            limit $4
        ) recent_measurements
        order by measured_at asc
        "#,
        sensor_id.uuid_v4(),
        window_start,
        window_end,
        limit,
    )
    .fetch_all(executor)
    .await?;

    Ok(points)
}

pub async fn latest_sensor_id(
    executor: impl PgExecutor<'_>,
) -> Result<Option<SensorId>, SensorMeasurementStoreError> {
    let sensor_id = sqlx::query_scalar!(
        r#"
        select sensor_id
        from sensor_measurements
        order by measured_at desc
        limit 1
        "#,
    )
    .fetch_optional(executor)
    .await?;

    Ok(sensor_id.map(SensorId::from))
}

pub async fn latest_sensor_measurement(
    executor: impl PgExecutor<'_>,
) -> Result<Option<SensorMeasurement>, SensorMeasurementStoreError> {
    let measurement = sqlx::query_as!(
        SensorMeasurementRecord,
        r#"
        select
            source_parent_hub_id,
            source_knot_id,
            sensor_id,
            sensor_kind as "sensor_kind: _",
            unit as "unit: StoredUnit",
            value,
            measured_at,
            received_at
        from sensor_measurements
        order by measured_at desc
        limit 1
        "#,
    )
    .fetch_optional(executor)
    .await?;

    Ok(measurement.map(SensorMeasurement::from))
}
