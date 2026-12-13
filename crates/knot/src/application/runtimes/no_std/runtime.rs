// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::application::{KnotCommand, KnotCommandHandler, SerialSensor};
use alloc::vec::Vec;
use core::marker::PhantomData;
#[cfg(feature = "knot-nostd-runtime")]
use {
    super::actuator_mapper::actuator_config,
    alloc::string::{String, ToString},
    arksync_actuator::application::protocol::{ActuatorConfig, ActuatorMessage, AddActuator},
    arksync_actuator::services::ActuatorService,
    arksync_event_router::EventPublisher,
    arksync_protocol::knot::{KnotConfig, KnotSensorBinding},
    arksync_utils::uuid::Uuid,
    chrono::{DateTime, Utc},
};

/// Errors returned by the platform-agnostic Knot runtime command handler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KnotRuntimeError {
    /// The requested serial sensor is already tracked by this Knot.
    SensorAlreadyListening,
    /// The requested serial sensor is not tracked by this Knot.
    SensorNotListening,
    /// The configuration would change the Knot identity assigned by the Hub.
    #[cfg(feature = "knot-nostd-runtime")]
    KnotIdMismatch,
}

/// Platform-agnostic Knot runtime state.
///
/// This runtime is the small `no_std` application core for a Knot. It owns the
/// Knot-side command state that does not depend on Tokio, Embassy, Linux, or an
/// ESP32 HAL. Concrete runners wrap it with a platform adapter, such as the
/// Tokio runtime used by the local hub MVP or a future Embassy runtime on ESP32.
#[derive(Default)]
pub struct KnotRuntime<'bus> {
    listened_serial_sensors: Vec<SerialSensor>,
    _bus: PhantomData<&'bus ()>,
    #[cfg(feature = "knot-nostd-runtime")]
    knot_id: Option<[u8; 16]>,
    #[cfg(feature = "knot-nostd-runtime")]
    sensor_bindings: Vec<KnotSensorBinding>,
    #[cfg(feature = "knot-nostd-runtime")]
    actuator_service: ActuatorService<'bus>,
}

impl KnotRuntime<'_> {
    /// Builds an empty Knot runtime state.
    pub fn new() -> Self {
        Self::default()
    }
}

impl<'bus> KnotRuntime<'bus> {
    /// Returns the serial sensors currently tracked by this Knot runtime.
    pub fn listened_serial_sensors(&self) -> &[SerialSensor] {
        &self.listened_serial_sensors
    }

    /// Connects actuator runtime output to an event producer.
    ///
    /// The no_std runtime owns the actuator config state. The concrete runtime
    /// provides the producer so emitted actuator status can be transported by
    /// Tokio, Embassy, MQTT, or another bus adapter.
    #[cfg(feature = "knot-nostd-runtime")]
    pub fn with_actuator_event_publisher(
        mut self,
        event_publisher: EventPublisher<'bus, ActuatorMessage>,
    ) -> Self {
        self.actuator_service = self.actuator_service.with_event_publisher(event_publisher);
        self
    }

    /// Returns actuator configs currently applied in the runtime.
    #[cfg(feature = "knot-nostd-runtime")]
    pub fn actuator_configs(&self) -> &[ActuatorConfig] {
        self.actuator_service.configs()
    }

    /// Observes one sensor value for actuator rule evaluation.
    ///
    /// The caller must provide the hub-stable `sensor_id` referenced by the
    /// actuator rules. Concrete runtimes are responsible for mapping local
    /// sensor events, such as a device UID, to this stable identifier from their
    /// applied Knot config.
    #[cfg(feature = "knot-nostd-runtime")]
    pub fn observe_actuator_sensor_value(
        &mut self,
        sensor_id: String,
        value: f64,
        occurred_at: DateTime<Utc>,
    ) {
        self.actuator_service
            .observe_sensor_value(sensor_id, value, occurred_at);
    }

    /// Observes one local sensor value by device UID for actuator rule evaluation.
    ///
    /// The runtime uses the hub-provided sensor bindings from the applied config to
    /// translate the physical sensor device UID into the stable `sensor_id`
    /// referenced by rules.
    #[cfg(feature = "knot-nostd-runtime")]
    pub fn observe_actuator_sensor_device_value(
        &mut self,
        device_uid: &str,
        value: f64,
        occurred_at: DateTime<Utc>,
    ) {
        let Some(binding) = self
            .sensor_bindings
            .iter()
            .find(|binding| binding.device_uid == device_uid)
        else {
            #[cfg(feature = "log")]
            log::debug!(
                "Knot actuator runtime ignored sensor value with no binding device_uid={} value={}",
                device_uid,
                value
            );
            return;
        };

        let sensor_id = Uuid::from_bytes(binding.sensor_id).to_string();
        #[cfg(feature = "log")]
        log::debug!(
            "Knot actuator runtime mapped sensor device_uid={} to sensor_id={} value={}",
            device_uid,
            sensor_id,
            value
        );
        self.actuator_service
            .observe_sensor_value(sensor_id, value, occurred_at);
    }

    fn listen_sensor(&mut self, sensor: SerialSensor) -> Result<(), KnotRuntimeError> {
        if self
            .listened_serial_sensors
            .iter()
            .any(|listened_sensor| listened_sensor == &sensor)
        {
            return Err(KnotRuntimeError::SensorAlreadyListening);
        }

        self.listened_serial_sensors.push(sensor);

        Ok(())
    }

    fn stop_listening_sensor(&mut self, sensor: SerialSensor) -> Result<(), KnotRuntimeError> {
        let Some(index) = self
            .listened_serial_sensors
            .iter()
            .position(|listened_sensor| listened_sensor == &sensor)
        else {
            return Err(KnotRuntimeError::SensorNotListening);
        };

        self.listened_serial_sensors.remove(index);

        Ok(())
    }

    /// Apply the actuator settings and sensor bindings accepted by the Knot session.
    #[cfg(feature = "knot-nostd-runtime")]
    pub fn apply_actuator_config(
        &mut self,
        config: KnotConfig,
        occurred_at: DateTime<Utc>,
    ) -> Result<(), KnotRuntimeError> {
        if self.knot_id.is_some_and(|id| id != config.knot_id) {
            return Err(KnotRuntimeError::KnotIdMismatch);
        }
        self.knot_id = Some(config.knot_id);
        self.sensor_bindings = config.sensor_bindings;

        for config in config.actuator_configs.into_iter().map(actuator_config) {
            #[cfg(feature = "log")]
            log::info!(
                "Knot actuator runtime applies actuator config config_id={} rules={}",
                config.config_id,
                config.rules.len()
            );
            self.actuator_service.handle_message(
                ActuatorMessage::AddActuator(AddActuator { config }),
                occurred_at,
            );
        }

        Ok(())
    }
}

impl KnotCommandHandler for KnotRuntime<'_> {
    type Error = KnotRuntimeError;

    fn handle(&mut self, command: KnotCommand) -> Result<(), Self::Error> {
        match command {
            KnotCommand::ListenSensor { sensor } => self.listen_sensor(sensor),
            KnotCommand::StopListeningSensor { sensor } => self.stop_listening_sensor(sensor),
        }
    }
}
