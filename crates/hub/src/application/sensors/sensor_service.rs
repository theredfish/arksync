// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::application::{HubSensorError, SensorRegistry};
use crate::domain::{
    ObservedSerialSensor, PluggedSensor, RegisteredSensor, Sensor, SensorId, SensorOverview,
    SensorRegistrationStatus,
};
use crate::infrastructure::store::{sensors as sensor_store, SensorStoreError};
use arksync_knot::domain::{KnotEventSource, KnotId};
use arksync_sensor::device_uid::DeviceUid;
use arksync_sensor::infrastructure::events::MeasuredSensor;
use arksync_sensor::sensor::DEFAULT_MEASUREMENT_INTERVAL;
use arksync_sensor::serial_port::SerialPortMetadata;
use chrono::{DateTime, Utc};
use sqlx::{PgExecutor, PgTransaction};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HubError {
    DuplicateSensorId,
    SensorAlreadyRegistered,
    SensorNotFound,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegisterSensor {
    pub sensor_id: SensorId,
    pub display_name: String,
    pub metadata: SerialPortMetadata,
    pub registered_at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenameSensor {
    pub sensor_id: SensorId,
    pub display_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoveSensor {
    pub sensor_id: SensorId,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HubSensorCommand {
    Register(RegisterSensor),
    Rename(RenameSensor),
    Remove(RemoveSensor),
}

pub trait HubSensorCommandHandler {
    type Error;

    fn handle(&mut self, command: HubSensorCommand) -> Result<(), Self::Error>;
}

pub async fn list_sensors(executor: impl PgExecutor<'_>) -> Result<Vec<Sensor>, HubSensorError> {
    Ok(sensor_store::list_sensors(executor).await?)
}

pub async fn insert_sensor(
    executor: impl PgExecutor<'_>,
    sensor: PluggedSensor,
) -> Result<Sensor, HubSensorError> {
    Ok(sensor_store::insert_sensor(executor, &sensor).await?)
}

pub(crate) async fn find_or_insert_plugged_sensor(
    txn: &mut PgTransaction<'_>,
    registry: &SensorRegistry,
    station_knot_id: KnotId,
    device_uid: &DeviceUid,
    sensor: &MeasuredSensor,
) -> Result<SensorId, HubSensorError> {
    if let Some(id) = find_sensor_id(&mut **txn, registry, station_knot_id, device_uid).await? {
        return Ok(id);
    }

    let plugged_sensor = PluggedSensor {
        station_knot_id,
        device_uid: device_uid.clone(),
        kind: sensor.kind,
        connection: sensor.connection.clone(),
        firmware: sensor.firmware,
        measurement_interval_ms: default_measurement_interval_ms(),
    };
    Ok(insert_sensor(&mut **txn, plugged_sensor).await?.id)
}

async fn find_sensor_id(
    executor: impl PgExecutor<'_>,
    registry: &SensorRegistry,
    station_knot_id: KnotId,
    device_uid: &DeviceUid,
) -> Result<Option<SensorId>, HubSensorError> {
    if let Some(id) = registry.sensor_id(station_knot_id, device_uid.as_ref()) {
        return Ok(Some(id));
    }

    match sensor_store::sensor_by_station_knot_id_and_device_uid(
        executor,
        station_knot_id,
        device_uid.as_ref(),
    )
    .await
    {
        Ok(sensor) => Ok(Some(sensor.id)),
        Err(SensorStoreError::NotFound) => Ok(None),
        Err(error) => Err(error.into()),
    }
}

#[derive(Default)]
pub struct HubService {
    registered_sensors: Vec<RegisteredSensor>,
    observed_serial_sensors: Vec<ObservedSerialSensor>,
}

impl HubService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_sensor(&mut self, command: RegisterSensor) -> Result<(), HubError> {
        if self
            .registered_sensors
            .iter()
            .any(|sensor| sensor.id == command.sensor_id)
        {
            return Err(HubError::DuplicateSensorId);
        }

        if self
            .registered_sensors
            .iter()
            .any(|sensor| sensor.metadata == command.metadata)
        {
            return Err(HubError::SensorAlreadyRegistered);
        }

        self.registered_sensors.push(RegisteredSensor {
            id: command.sensor_id,
            display_name: command.display_name,
            metadata: command.metadata,
            registered_at: command.registered_at,
        });

        Ok(())
    }

    pub fn rename_sensor(&mut self, command: RenameSensor) -> Result<(), HubError> {
        let sensor = self
            .registered_sensors
            .iter_mut()
            .find(|sensor| sensor.id == command.sensor_id)
            .ok_or(HubError::SensorNotFound)?;

        sensor.display_name = command.display_name;

        Ok(())
    }

    pub fn remove_sensor(&mut self, command: RemoveSensor) -> Result<(), HubError> {
        let Some(index) = self
            .registered_sensors
            .iter()
            .position(|sensor| sensor.id == command.sensor_id)
        else {
            return Err(HubError::SensorNotFound);
        };

        self.registered_sensors.remove(index);

        Ok(())
    }

    pub fn list_sensors_overview(&self) -> Vec<SensorOverview> {
        let mut overview = Vec::new();

        for observed in &self.observed_serial_sensors {
            let registered = self
                .registered_sensors
                .iter()
                .find(|sensor| sensor.metadata == observed.metadata);

            overview.push(SensorOverview::from_observed(observed, registered));
        }

        for registered in &self.registered_sensors {
            if self
                .observed_serial_sensors
                .iter()
                .any(|observed| observed.metadata == registered.metadata)
            {
                continue;
            }

            overview.push(SensorOverview {
                sensor_id: Some(registered.id),
                display_name: registered.display_name.clone(),
                metadata: registered.metadata.clone(),
                status: SensorRegistrationStatus::Registered,
                first_observed_at: None,
                last_observed_at: None,
                last_received_at: None,
            });
        }

        overview
    }

    pub(crate) fn observe_serial_sensor(
        &mut self,
        source: KnotEventSource,
        metadata: SerialPortMetadata,
        observed_at: DateTime<Utc>,
        received_at: DateTime<Utc>,
    ) {
        if let Some(observed) = self
            .observed_serial_sensors
            .iter_mut()
            .find(|sensor| sensor.metadata == metadata)
        {
            observed.source = source;
            observed.last_observed_at = observed_at;
            observed.last_received_at = received_at;
            return;
        }

        self.observed_serial_sensors.push(ObservedSerialSensor {
            source,
            metadata,
            first_observed_at: observed_at,
            last_observed_at: observed_at,
            last_received_at: received_at,
        });
    }
}

impl HubSensorCommandHandler for HubService {
    type Error = HubError;

    fn handle(&mut self, command: HubSensorCommand) -> Result<(), Self::Error> {
        match command {
            HubSensorCommand::Register(command) => self.register_sensor(command),
            HubSensorCommand::Rename(command) => self.rename_sensor(command),
            HubSensorCommand::Remove(command) => self.remove_sensor(command),
        }
    }
}

pub fn default_measurement_interval_ms() -> i32 {
    DEFAULT_MEASUREMENT_INTERVAL.as_millis() as i32
}
