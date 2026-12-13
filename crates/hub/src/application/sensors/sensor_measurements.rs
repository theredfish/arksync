// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::application::HubSensorError;
use crate::domain::{SensorId, SensorMeasurement, SensorMeasurementPoint, SensorTimeSeries};
use crate::infrastructure::store::sensor_measurements as sensor_measurement_store;
use arksync_event_router::EventId;
use chrono::{DateTime, Utc};
use sqlx::PgExecutor;

pub async fn record_sensor_measurement(
    executor: impl PgExecutor<'_>,
    event_id: EventId,
    measurement: &SensorMeasurement,
) -> Result<(), HubSensorError> {
    Ok(
        sensor_measurement_store::insert_sensor_measurement(executor, event_id, measurement)
            .await?,
    )
}

pub async fn load_sensor_time_series(
    executor: impl PgExecutor<'_>,
    sensor_id: SensorId,
    window_start: DateTime<Utc>,
    window_end: DateTime<Utc>,
    limit: i64,
) -> Result<SensorTimeSeries, HubSensorError> {
    let measurements = sensor_measurement_store::list_sensor_measurements_since(
        executor,
        sensor_id,
        window_start,
        limit,
    )
    .await?;
    let points = measurements
        .into_iter()
        .filter(|measurement| measurement.measured_at <= window_end)
        .map(|measurement| SensorMeasurementPoint {
            measured_at: measurement.measured_at,
            value: measurement.value,
            unit: measurement.unit,
        })
        .collect();

    Ok(SensorTimeSeries {
        sensor_id,
        window_start,
        window_end,
        points,
    })
}

pub async fn load_latest_sensor_time_series(
    executor: impl PgExecutor<'_> + Copy,
    window_start: DateTime<Utc>,
    window_end: DateTime<Utc>,
    limit: i64,
) -> Result<Option<SensorTimeSeries>, HubSensorError> {
    let Some(sensor_id) = sensor_measurement_store::latest_sensor_id(executor).await? else {
        return Ok(None);
    };

    load_sensor_time_series(executor, sensor_id, window_start, window_end, limit)
        .await
        .map(Some)
}

pub async fn load_latest_sensor_measurement(
    executor: impl PgExecutor<'_>,
) -> Result<Option<SensorMeasurement>, HubSensorError> {
    Ok(sensor_measurement_store::latest_sensor_measurement(executor).await?)
}
