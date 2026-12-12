// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use sqlx::PgExecutor;

use super::sensor_measurement_definitions::{measurement_unit_as_str, SensorMeasurementRecord};
use crate::domain::{SensorId, SensorMeasurement};
use crate::infrastructure::store::sensor_kind_as_str;
use arksync_event_router::EventId;
use arksync_knot::domain::KnotEventSource;
use arksync_utils::time::Timestamp;
use arksync_utils::uuid::Uuid;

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
            $5::sensor_kind,
            $6,
            $7,
            to_timestamp($8::double precision / 1000.0),
            to_timestamp($9::double precision / 1000.0)
        )
        "#,
    )
    .bind(event_id.uuid_v4())
    .bind(hub_id.uuid_v4())
    .bind(knot_id.uuid_v4())
    .bind(measurement.sensor_id.uuid_v4())
    .bind(sensor_kind_as_str(measurement.kind))
    .bind(measurement_unit_as_str(measurement.unit))
    .bind(measurement.value)
    .bind(measurement.measured_at.unix_millis)
    .bind(measurement.received_at.unix_millis)
    .execute(executor)
    .await?;

    Ok(())
}

pub async fn list_sensor_measurements_since(
    executor: impl PgExecutor<'_>,
    sensor_id: SensorId,
    since: Timestamp,
    limit: i64,
) -> Result<Vec<SensorMeasurement>, SensorMeasurementStoreError> {
    let measurements = sqlx::query_as::<_, SensorMeasurementRecord>(
        r#"
        select *
        from (
            select
                source_parent_hub_id,
                source_knot_id,
                sensor_id,
                sensor_kind::text as sensor_kind,
                unit,
                value,
                (extract(epoch from measured_at) * 1000)::bigint as measured_at_unix_millis,
                (extract(epoch from received_at) * 1000)::bigint as received_at_unix_millis
            from sensor_measurements
            where sensor_id = $1
                and measured_at >= to_timestamp($2::double precision / 1000.0)
            order by measured_at desc
            limit $3
        ) recent_measurements
        order by measured_at_unix_millis asc
        "#,
    )
    .bind(sensor_id.uuid_v4())
    .bind(since.unix_millis)
    .bind(limit)
    .fetch_all(executor)
    .await?;

    Ok(measurements
        .into_iter()
        .map(SensorMeasurement::from)
        .collect())
}

pub async fn latest_sensor_id(
    executor: impl PgExecutor<'_>,
) -> Result<Option<SensorId>, SensorMeasurementStoreError> {
    let sensor_id = sqlx::query_scalar::<_, Uuid>(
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
    let measurement = sqlx::query_as::<_, SensorMeasurementRecord>(
        r#"
        select
            source_parent_hub_id,
            source_knot_id,
            sensor_id,
            sensor_kind::text as sensor_kind,
            unit,
            value,
            (extract(epoch from measured_at) * 1000)::bigint as measured_at_unix_millis,
            (extract(epoch from received_at) * 1000)::bigint as received_at_unix_millis
        from sensor_measurements
        order by measured_at desc
        limit 1
        "#,
    )
    .fetch_optional(executor)
    .await?;

    Ok(measurement.map(SensorMeasurement::from))
}
