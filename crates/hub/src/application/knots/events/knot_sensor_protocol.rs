// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use arksync_event_router::{EventEnvelope, EventId};
use arksync_knot::domain::{KnotEventSource, KnotHubId, KnotId};
use arksync_protocol::knot::{
    KnotMeasurementUnit, KnotSensorConnection, KnotSensorDescriptor, KnotSensorKind,
    KnotSensorMessage,
};
use arksync_sensor::core::MeasurementUnit;
use arksync_sensor::device_uid::DeviceUid;
use arksync_sensor::infrastructure::events::{
    MeasuredSensor, SensorConnectionMetadata, SensorEvent, SensorMeasurement,
    SensorMeasurementRecorded, SensorProvisioned, SensorProvisioningConflict, SerialSensorPlugged,
};
use arksync_sensor::serial_port::SerialPortMetadata;
use chrono::{DateTime, Utc};
use eyre::{eyre, Result, WrapErr};
use sqlx::PgTransaction;

use crate::application::{
    find_or_insert_plugged_sensor, record_sensor_measurement, HubSensorEventEnvelope,
    SensorRegistry,
};
use crate::domain::{Knot, SensorId};
use crate::infrastructure::store::knot_store;

pub(super) async fn handle_knot_sensor_protocol(
    txn: &mut PgTransaction<'_>,
    event_id: EventId,
    hardware_uid: &str,
    message: &KnotSensorMessage,
    occurred_at: DateTime<Utc>,
    received_at: DateTime<Utc>,
    sensor_registry: &SensorRegistry,
) -> Result<SensorProtocolEffects> {
    let knot = knot_store::knot_by_hardware_uid(&mut **txn, hardware_uid)
        .await
        .map_err(|error| match error {
            knot_store::KnotStoreError::NotFound => eyre::Report::new(InvalidSensorPayload),
            error => eyre!("failed to load Knot for sensor message: {error:?}"),
        })?;
    let source = knot_source(&knot);
    let mut projected_events = Vec::new();
    let mut remembered_sensors = Vec::new();

    match message {
        KnotSensorMessage::Plugged(plugged) => {
            if let KnotSensorConnection::Uart(metadata) = &plugged.connection {
                projected_events.push(EventEnvelope::new_with_id(
                    event_id,
                    source,
                    occurred_at,
                    SensorEvent::SerialSensorPlugged(SerialSensorPlugged {
                        metadata: serial_port(metadata),
                    }),
                ));
            }
        }
        KnotSensorMessage::Provisioned(provisioned) => {
            let device_uid = device_uid(&provisioned.device_uid)?;
            let sensor = measured_sensor(&provisioned.sensor);
            let sensor_id =
                find_or_insert_plugged_sensor(txn, sensor_registry, knot.id, &device_uid, &sensor)
                    .await
                    .wrap_err("failed to find or insert provisioned sensor")?;
            remembered_sensors.push((device_uid.to_string(), sensor_id));
            projected_events.push(EventEnvelope::new_with_id(
                event_id,
                source,
                occurred_at,
                SensorEvent::SensorProvisioned(SensorProvisioned { device_uid, sensor }),
            ));
        }
        KnotSensorMessage::ProvisioningConflict(conflict) => {
            projected_events.push(EventEnvelope::new_with_id(
                event_id,
                source,
                occurred_at,
                SensorEvent::SensorProvisioningConflict(SensorProvisioningConflict {
                    reason: conflict.reason.clone(),
                    sensor: measured_sensor(&conflict.sensor),
                }),
            ));
        }
        KnotSensorMessage::Measurements(batch) => {
            for measurement in &batch.measurements {
                let device_uid = device_uid(&measurement.device_uid)?;
                let sensor = measured_sensor(&measurement.sensor);
                let sensor_id = find_or_insert_plugged_sensor(
                    txn,
                    sensor_registry,
                    knot.id,
                    &device_uid,
                    &sensor,
                )
                .await
                .wrap_err("failed to find or insert measured sensor")?;
                record_sensor_measurement(
                    &mut **txn,
                    event_id,
                    &crate::domain::SensorMeasurement {
                        source: source.clone(),
                        sensor_id,
                        kind: sensor.kind,
                        value: measurement.value,
                        unit: measurement_unit(measurement.unit),
                        measured_at: measurement.measured_at,
                        received_at,
                    },
                )
                .await
                .wrap_err("failed to persist Knot sensor measurement")?;
                remembered_sensors.push((device_uid.to_string(), sensor_id));
                projected_events.push(EventEnvelope::new_with_id(
                    event_id,
                    source.clone(),
                    measurement.measured_at,
                    SensorEvent::SensorMeasurementRecorded(SensorMeasurementRecorded {
                        device_uid,
                        sensor,
                        measurement: SensorMeasurement {
                            value: measurement.value,
                            unit: measurement_unit(measurement.unit),
                            measured_at: measurement.measured_at,
                        },
                    }),
                ));
            }
        }
    }

    Ok(SensorProtocolEffects {
        events: projected_events,
        knot_id: knot.id,
        remembered_sensors,
    })
}

pub(super) struct SensorProtocolEffects {
    pub events: Vec<HubSensorEventEnvelope>,
    pub knot_id: KnotId,
    pub remembered_sensors: Vec<(String, SensorId)>,
}

fn knot_source(knot: &Knot) -> KnotEventSource {
    KnotEventSource::Knot {
        hub_id: KnotHubId::from(knot.hub_id.uuid_v4()),
        knot_id: knot.id,
    }
}

fn measured_sensor(sensor: &KnotSensorDescriptor) -> MeasuredSensor {
    MeasuredSensor {
        hardware_uid: sensor.hardware_uid.clone(),
        kind: match sensor.kind {
            KnotSensorKind::Temperature => {
                arksync_sensor::infrastructure::events::SensorKind::Temperature
            }
            KnotSensorKind::Custom => arksync_sensor::infrastructure::events::SensorKind::Custom,
        },
        connection: match &sensor.connection {
            KnotSensorConnection::Uart(metadata) => {
                SensorConnectionMetadata::Uart(serial_port(metadata))
            }
            KnotSensorConnection::I2c { address } => {
                SensorConnectionMetadata::I2c { address: *address }
            }
        },
        firmware: sensor.firmware,
    }
}

fn serial_port(metadata: &arksync_protocol::knot::KnotSerialPort) -> SerialPortMetadata {
    SerialPortMetadata {
        port_name: metadata.port_name.clone(),
        serial_number: metadata.serial_number.clone(),
        baud_rate: metadata.baud_rate,
    }
}

fn measurement_unit(unit: KnotMeasurementUnit) -> MeasurementUnit {
    match unit {
        KnotMeasurementUnit::Celsius => MeasurementUnit::Celsius,
        KnotMeasurementUnit::Raw => MeasurementUnit::Raw,
    }
}

#[arksync_macros::error]
pub(super) struct InvalidSensorPayload;

fn device_uid(value: &str) -> Result<DeviceUid> {
    DeviceUid::try_from(value).map_err(|_| InvalidSensorPayload.into())
}
