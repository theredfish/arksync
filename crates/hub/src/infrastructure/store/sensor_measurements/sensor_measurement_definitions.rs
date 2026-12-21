// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::domain::{SensorKind, SensorMeasurement};
use arksync_knot::domain::KnotEventSource;
use arksync_sensor::core::MeasurementUnit;
use arksync_utils::uuid::Uuid;
use chrono::{DateTime, Utc};

#[derive(sqlx::Decode)]
#[sqlx(transparent)]
pub(super) struct StoredUnit(String);

impl From<StoredUnit> for MeasurementUnit {
    fn from(unit: StoredUnit) -> Self {
        unit.0.parse().unwrap_or(Self::Raw)
    }
}

pub(super) struct SensorMeasurementRecord {
    pub source_parent_hub_id: Uuid,
    pub source_knot_id: Uuid,
    pub sensor_id: Uuid,
    pub sensor_kind: SensorKind,
    pub unit: MeasurementUnit,
    pub value: f64,
    pub measured_at: DateTime<Utc>,
    pub received_at: DateTime<Utc>,
}

impl From<SensorMeasurementRecord> for SensorMeasurement {
    fn from(record: SensorMeasurementRecord) -> Self {
        Self {
            source: KnotEventSource::Knot {
                hub_id: record.source_parent_hub_id.into(),
                knot_id: record.source_knot_id.into(),
            },
            sensor_id: record.sensor_id.into(),
            kind: record.sensor_kind,
            value: record.value,
            unit: record.unit,
            measured_at: record.measured_at,
            received_at: record.received_at,
        }
    }
}
