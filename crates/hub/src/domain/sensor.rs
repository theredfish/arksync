// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pub use arksync_ids::SensorId;
use arksync_knot::domain::{KnotEventSource, KnotId};
use arksync_sensor::core::MeasurementUnit;
use arksync_sensor::device_uid::DeviceUid;
use arksync_sensor::infrastructure::events::{
    SensorConnectionMetadata, SensorKind as HardwareSensorKind,
};
use arksync_sensor::serial_port::SerialPortMetadata;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "sensor_kind", rename_all = "snake_case")]
pub enum SensorKind {
    Temperature,
    Ph,
    Ec,
    Humidity,
    Co2,
    Custom,
}

impl From<HardwareSensorKind> for SensorKind {
    fn from(kind: HardwareSensorKind) -> Self {
        match kind {
            HardwareSensorKind::Temperature => Self::Temperature,
            HardwareSensorKind::Custom => Self::Custom,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "sensor_driver", rename_all = "snake_case")]
pub enum SensorDriver {
    AtlasScientificEzo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "sensor_protocol", rename_all = "snake_case")]
pub enum SensorProtocol {
    Uart,
    I2c,
}

impl From<&SensorConnectionMetadata> for SensorProtocol {
    fn from(connection: &SensorConnectionMetadata) -> Self {
        match connection {
            SensorConnectionMetadata::Uart(_) => Self::Uart,
            SensorConnectionMetadata::I2c { .. } => Self::I2c,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SensorRegistrationStatus {
    Discovered,
    Registered,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct RegisteredSensor {
    pub id: SensorId,
    pub display_name: String,
    pub metadata: SerialPortMetadata,
    pub registered_at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ObservedSerialSensor {
    pub source: KnotEventSource,
    pub metadata: SerialPortMetadata,
    pub first_observed_at: DateTime<Utc>,
    pub last_observed_at: DateTime<Utc>,
    pub last_received_at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SensorOverview {
    pub sensor_id: Option<SensorId>,
    pub display_name: String,
    pub metadata: SerialPortMetadata,
    pub status: SensorRegistrationStatus,
    pub first_observed_at: Option<DateTime<Utc>>,
    pub last_observed_at: Option<DateTime<Utc>>,
    pub last_received_at: Option<DateTime<Utc>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PluggedSensor {
    pub knot_id: KnotId,
    pub device_uid: DeviceUid,
    pub kind: SensorKind,
    pub connection: SensorConnectionMetadata,
    pub firmware: Option<f64>,
    pub measurement_interval_ms: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Sensor {
    pub id: SensorId,
    pub knot_id: KnotId,
    pub device_uid: String,
    pub display_name: Option<String>,
    pub kind: SensorKind,
    pub driver: SensorDriver,
    pub protocol: SensorProtocol,
    pub connection: Value,
    pub firmware: Option<f64>,
    pub measurement_interval_ms: i32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SensorMeasurement {
    pub source: KnotEventSource,
    pub sensor_id: SensorId,
    pub kind: SensorKind,
    pub value: f64,
    pub unit: MeasurementUnit,
    pub measured_at: DateTime<Utc>,
    pub received_at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SensorMeasurementPoint {
    pub measured_at: DateTime<Utc>,
    pub value: f64,
    pub unit: MeasurementUnit,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct SensorTimeSeries {
    pub sensor_id: SensorId,
    pub window_start: DateTime<Utc>,
    pub window_end: DateTime<Utc>,
    pub points: Vec<SensorMeasurementPoint>,
}

impl SensorOverview {
    pub fn from_observed(
        observed: &ObservedSerialSensor,
        registered: Option<&RegisteredSensor>,
    ) -> Self {
        let sensor_id = registered.map(|sensor| sensor.id);
        let display_name = registered
            .map(|sensor| sensor.display_name.clone())
            .unwrap_or_else(|| observed.metadata.serial_number.to_string());
        let status = if registered.is_some() {
            SensorRegistrationStatus::Registered
        } else {
            SensorRegistrationStatus::Discovered
        };

        Self {
            sensor_id,
            display_name,
            metadata: observed.metadata.clone(),
            status,
            first_observed_at: Some(observed.first_observed_at),
            last_observed_at: Some(observed.last_observed_at),
            last_received_at: Some(observed.last_received_at),
        }
    }
}
