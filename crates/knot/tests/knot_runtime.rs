// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use arksync_knot::application::{
    KnotCommand, KnotCommandHandler, KnotRuntime, KnotRuntimeError, SerialSensor,
};
#[cfg(feature = "knot-nostd-runtime")]
use {
    arksync_actuator::application::protocol::ActuatorMessage,
    arksync_event_router::{EventEnvelope, EventRouter},
    arksync_ids::{ActuatorId, ActuatorRuleId, KnotId, SensorId},
    arksync_knot::application::knot_actuator_message,
    arksync_protocol::knot::{
        KnotActuatorBackend, KnotActuatorConfig, KnotActuatorConnection, KnotActuatorDescriptor,
        KnotActuatorKind, KnotActuatorMessage, KnotActuatorProtocol, KnotActuatorRule,
        KnotActuatorRuleAssertion, KnotActuatorRuleEffect, KnotConfig, KnotGpioActuatorConnection,
        KnotSensorBinding,
    },
    chrono::{DateTime, Utc},
};

fn serial_sensor(serial_number: &str) -> SerialSensor {
    SerialSensor {
        port_name: "/dev/ttyUSB0".to_string(),
        serial_number: serial_number.to_string(),
        baud_rate: 9_600,
    }
}

#[test]
fn knot_runtime_handles_sensor_listening_commands() {
    let sensor = serial_sensor("rtd-serial-1");
    let mut runtime = KnotRuntime::new();

    runtime
        .handle(KnotCommand::ListenSensor {
            sensor: sensor.clone(),
        })
        .unwrap();

    assert_eq!(runtime.listened_serial_sensors(), &[sensor]);
}

#[test]
fn knot_runtime_rejects_duplicate_listening_commands() {
    let sensor = serial_sensor("rtd-serial-1");
    let mut runtime = KnotRuntime::new();

    runtime
        .handle(KnotCommand::ListenSensor {
            sensor: sensor.clone(),
        })
        .unwrap();
    let result = runtime.handle(KnotCommand::ListenSensor { sensor });

    assert_eq!(result, Err(KnotRuntimeError::SensorAlreadyListening));
}

#[cfg(feature = "knot-nostd-runtime")]
fn actuator_config() -> KnotActuatorConfig {
    KnotActuatorConfig {
        config_id: ActuatorId::from_bytes([4; 16]),
        version: 1,
        enabled: true,
        device_uid: "relay-gpio17".to_string(),
        actuator: KnotActuatorDescriptor {
            id: ActuatorId::from_bytes([4; 16]),
            kind: KnotActuatorKind::Relay,
            backend: KnotActuatorBackend::LinuxGpiod,
            protocol: KnotActuatorProtocol::Gpio,
            connection: KnotActuatorConnection::Gpio(KnotGpioActuatorConnection {
                pin: 17,
                pin_scheme: Some("bcm".to_string()),
                active_low: true,
            }),
            channels: None,
            model: None,
        },
        rules: vec![],
    }
}

#[cfg(feature = "knot-nostd-runtime")]
fn timestamp() -> DateTime<Utc> {
    DateTime::from_timestamp_millis(1_780_000_000_000).unwrap()
}

#[cfg(feature = "knot-nostd-runtime")]
fn config() -> KnotConfig {
    KnotConfig {
        version: 1,
        knot_id: KnotId::from_bytes([2; 16]),
        sensor_bindings: vec![],
        actuator_configs: vec![actuator_config()],
    }
}

#[cfg(feature = "knot-nostd-runtime")]
#[test]
fn knot_runtime_applies_protocol_config_and_keeps_its_assigned_identity() {
    let mut runtime = KnotRuntime::new();
    runtime
        .apply_actuator_config(config(), timestamp())
        .unwrap();
    let other = KnotConfig {
        knot_id: KnotId::from_bytes([3; 16]),
        actuator_configs: vec![],
        ..config()
    };
    assert_eq!(
        runtime.apply_actuator_config(other, timestamp()),
        Err(KnotRuntimeError::KnotIdMismatch)
    );
    let [relay] = runtime.actuator_configs() else {
        panic!("expected one relay");
    };
    assert_eq!(relay.config_id, ActuatorId::from_bytes([4; 16]));
    assert_eq!(relay.version, 1);
}

#[cfg(feature = "knot-nostd-runtime")]
#[test]
fn bound_sensor_drives_a_rule_and_emits_actuator_reports() {
    let mut config = config();
    let sensor_id = SensorId::from_bytes([1; 16]);
    config.sensor_bindings.push(KnotSensorBinding {
        sensor_id,
        device_uid: "probe".into(),
    });
    config.actuator_configs[0].rules.push(KnotActuatorRule {
        rule_id: ActuatorRuleId::from_bytes([5; 16]),
        version: 1,
        enabled: true,
        sensor_id,
        assertion: KnotActuatorRuleAssertion::GreaterThanOrEqual { threshold: 40.0 },
        effect: KnotActuatorRuleEffect::SetActiveWhenMatched {
            active_when_matched: true,
            active_when_unmatched: false,
        },
    });
    let (tx, rx) = std::sync::mpsc::channel();
    let mut router = EventRouter::new();
    router.subscribe(move |event: &EventEnvelope<ActuatorMessage>| {
        tx.send(knot_actuator_message(event.payload.clone()).unwrap())
            .unwrap();
        Ok(())
    });
    let mut runtime = KnotRuntime::new().with_actuator_event_publisher(router.publisher());
    runtime.apply_actuator_config(config, timestamp()).unwrap();
    assert_eq!(
        rx.try_recv().unwrap(),
        KnotActuatorMessage::ConfigApplied {
            config_id: ActuatorId::from_bytes([4; 16]),
            version: 1,
        }
    );
    let KnotActuatorMessage::RuntimeStatus { actuators } = rx.try_recv().unwrap() else {
        panic!("expected actuator status");
    };
    assert_eq!(actuators[0].config_id, ActuatorId::from_bytes([4; 16]));
    runtime.observe_actuator_sensor_device_value("probe", 41.0, timestamp());
    assert_eq!(
        rx.try_recv().unwrap(),
        KnotActuatorMessage::StateChanged {
            config_id: ActuatorId::from_bytes([4; 16]),
            actuator_id: ActuatorId::from_bytes([4; 16]),
            rule_id: ActuatorRuleId::from_bytes([5; 16]),
            sensor_id,
            sensor_value: 41.0,
            active: true,
        }
    );
}
