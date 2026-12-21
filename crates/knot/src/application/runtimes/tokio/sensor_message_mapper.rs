// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use arksync_protocol::knot::{
    KnotMeasurementUnit, KnotSensorConnection, KnotSensorDescriptor, KnotSensorKind,
    KnotSensorMeasurement, KnotSensorMeasurementBatch, KnotSensorMessage, KnotSensorPlugged,
    KnotSensorProvisioned, KnotSensorProvisioningConflict,
};
use arksync_sensor::core::MeasurementUnit;
use arksync_sensor::infrastructure::events::{
    MeasuredSensor, SensorConnectionMetadata, SensorEvent, SensorKind,
};

pub(super) fn knot_sensor_message(event: SensorEvent) -> KnotSensorMessage {
    match event {
        SensorEvent::SerialSensorPlugged(plugged) => {
            KnotSensorMessage::Plugged(KnotSensorPlugged {
                connection: KnotSensorConnection::Uart(plugged.metadata),
            })
        }
        SensorEvent::SensorProvisioned(provisioned) => {
            KnotSensorMessage::Provisioned(KnotSensorProvisioned {
                device_uid: provisioned.device_uid.to_string(),
                sensor: sensor_descriptor(provisioned.sensor),
            })
        }
        SensorEvent::SensorProvisioningConflict(conflict) => {
            KnotSensorMessage::ProvisioningConflict(KnotSensorProvisioningConflict {
                reason: conflict.reason,
                sensor: sensor_descriptor(conflict.sensor),
            })
        }
        SensorEvent::SensorMeasurementRecorded(recorded) => {
            KnotSensorMessage::Measurements(KnotSensorMeasurementBatch {
                measurements: alloc::vec![KnotSensorMeasurement {
                    device_uid: recorded.device_uid.to_string(),
                    sensor: sensor_descriptor(recorded.sensor),
                    value: recorded.measurement.value,
                    unit: measurement_unit(recorded.measurement.unit),
                    measured_at: recorded.measurement.measured_at,
                }],
            })
        }
    }
}

fn sensor_descriptor(sensor: MeasuredSensor) -> KnotSensorDescriptor {
    KnotSensorDescriptor {
        hardware_uid: sensor.hardware_uid,
        kind: match sensor.kind {
            SensorKind::Temperature => KnotSensorKind::Temperature,
            SensorKind::Custom => KnotSensorKind::Custom,
        },
        connection: match sensor.connection {
            SensorConnectionMetadata::Uart(metadata) => KnotSensorConnection::Uart(metadata),
            SensorConnectionMetadata::I2c { address } => KnotSensorConnection::I2c { address },
        },
        firmware: sensor.firmware,
    }
}

fn measurement_unit(unit: MeasurementUnit) -> KnotMeasurementUnit {
    match unit {
        MeasurementUnit::Celsius => KnotMeasurementUnit::Celsius,
        MeasurementUnit::Raw => KnotMeasurementUnit::Raw,
    }
}
