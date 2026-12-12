// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::domain::SensorMeasurement;
use crate::infrastructure::store::sensor_kind_from_str;
use arksync_event_router::Timestamp;
use arksync_knot::domain::KnotEventSource;
use arksync_sensor::infrastructure::events::MeasurementUnit;
use arksync_utils::uuid::Uuid;
use sqlx::FromRow;

#[derive(Clone, Debug, FromRow)]
pub(super) struct SensorMeasurementRecord {
    pub source_parent_hub_id: Uuid,
    pub source_knot_id: Uuid,
    pub sensor_id: Uuid,
    pub sensor_kind: String,
    pub unit: String,
    pub value: f64,
    pub measured_at_unix_millis: i64,
    pub received_at_unix_millis: i64,
}

impl From<SensorMeasurementRecord> for SensorMeasurement {
    fn from(record: SensorMeasurementRecord) -> Self {
        Self {
            source: KnotEventSource::Knot {
                hub_id: record.source_parent_hub_id.into(),
                knot_id: record.source_knot_id.into(),
            },
            sensor_id: record.sensor_id.into(),
            kind: sensor_kind_from_str(&record.sensor_kind),
            value: record.value,
            unit: measurement_unit_from_str(&record.unit),
            measured_at: Timestamp::from_unix_millis(record.measured_at_unix_millis),
            received_at: Timestamp::from_unix_millis(record.received_at_unix_millis),
        }
    }
}

pub(super) fn measurement_unit_as_str(unit: MeasurementUnit) -> &'static str {
    match unit {
        MeasurementUnit::Celsius => "celsius",
        MeasurementUnit::Raw => "raw",
    }
}

fn measurement_unit_from_str(unit: &str) -> MeasurementUnit {
    match unit {
        "celsius" => MeasurementUnit::Celsius,
        _ => MeasurementUnit::Raw,
    }
}
