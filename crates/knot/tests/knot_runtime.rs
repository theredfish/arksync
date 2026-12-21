// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use arksync_knot::application::{
    KnotCommand, KnotCommandHandler, KnotRuntime, KnotRuntimeError, SerialSensor,
};
#[cfg(feature = "knot-nostd-runtime")]
use {
    arksync_actuator::application::protocol::{ActuatorMessage, AddActuator, ConfigRejected},
    arksync_event_router::{EventEnvelope, EventId, EventRouter},
    arksync_ids::{ActuatorId, ActuatorRuleId, HubId, KnotId, SensorId},
    arksync_knot::application::knot_actuator_message,
    arksync_protocol::knot::{
        KnotActuatorBackend, KnotActuatorConfig, KnotActuatorConfigApplied, KnotActuatorConnection,
        KnotActuatorDescriptor, KnotActuatorKind, KnotActuatorMessage, KnotActuatorProtocol,
        KnotActuatorRule, KnotActuatorRuleAssertion, KnotActuatorRuleEffect,
        KnotActuatorStateChanged, KnotConfig, KnotControlMessage, KnotEnvelope,
        KnotGpioActuatorConnection, KnotSensorBinding,
    },
    arksync_protocol::{decode_frame, encode_frame, ArkSyncActor},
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
fn actuator_config(id: ActuatorId, pin: u16) -> KnotActuatorConfig {
    KnotActuatorConfig {
        version: 1,
        enabled: true,
        device_uid: format!("relay-gpio{pin}"),
        actuator: KnotActuatorDescriptor {
            id,
            kind: KnotActuatorKind::Relay,
            backend: KnotActuatorBackend::LinuxGpiod,
            protocol: KnotActuatorProtocol::Gpio,
            connection: KnotActuatorConnection::Gpio(KnotGpioActuatorConnection {
                pin,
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
        actuator_configs: vec![actuator_config(ActuatorId::from_bytes([4; 16]), 17)],
    }
}

#[cfg(feature = "knot-nostd-runtime")]
#[test]
fn actuator_config_and_state_frames_carry_the_actuator_id_once() {
    let config = config();
    let actuator_id = config.actuator_configs[0].actuator.id;
    let command = KnotEnvelope::new_with_id(
        EventId::from_bytes([1; 16]),
        ArkSyncActor::Hub {
            hub_id: HubId::from_bytes([3; 16]),
        },
        timestamp(),
        KnotControlMessage::Configure(config).into(),
    );
    let report = KnotEnvelope::new_with_id(
        EventId::from_bytes([5; 16]),
        ArkSyncActor::Knot {
            hardware_uid: "knot-1".into(),
        },
        timestamp(),
        KnotActuatorMessage::StateChanged(KnotActuatorStateChanged {
            actuator_id,
            rule_id: ActuatorRuleId::from_bytes([6; 16]),
            sensor_id: SensorId::from_bytes([7; 16]),
            sensor_value: 41.0,
            active: true,
        })
        .into(),
    );

    let mut buffer = [0; 256];
    for envelope in [command, report] {
        let frame = encode_frame(&envelope, &mut buffer).unwrap();
        let id = actuator_id.as_bytes();
        assert_eq!(
            frame.windows(id.len()).filter(|bytes| *bytes == id).count(),
            1
        );
        assert_eq!(decode_frame(frame).unwrap(), envelope);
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
    assert_eq!(relay.actuator.id, ActuatorId::from_bytes([4; 16]));
    assert_eq!(relay.version, 1);
}

#[cfg(feature = "knot-nostd-runtime")]
#[test]
fn knot_runtime_replaces_only_the_target_actuator_across_revisions() {
    let mut runtime = KnotRuntime::new();
    let mut config = config();
    let first_id = config.actuator_configs[0].actuator.id;
    let second_id = ActuatorId::from_bytes([5; 16]);
    config.actuator_configs.push(actuator_config(second_id, 18));
    runtime
        .apply_actuator_config(config.clone(), timestamp())
        .unwrap();

    config.version += 1;
    config.actuator_configs[1].version += 1;
    config.actuator_configs[1].enabled = false;
    config.actuator_configs.reverse();
    runtime.apply_actuator_config(config, timestamp()).unwrap();

    let relays = runtime.actuator_configs();
    assert_eq!(relays.len(), 2);
    let relay = |id| {
        relays
            .iter()
            .find(|config| config.actuator.id == id)
            .unwrap()
    };
    assert_eq!(relay(first_id).version, 1);
    assert!(relay(first_id).enabled);
    assert_eq!(relay(second_id).version, 2);
    assert!(!relay(second_id).enabled);
}

#[cfg(feature = "knot-nostd-runtime")]
#[test]
fn bound_sensor_drives_a_rule_and_emits_actuator_reports() {
    let mut config = config();
    let actuator_id = config.actuator_configs[0].actuator.id;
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
        tx.send(knot_actuator_message(&event.payload).unwrap())
            .unwrap();
        Ok(())
    });
    let mut runtime = KnotRuntime::new().with_actuator_event_publisher(router.publisher());
    runtime.apply_actuator_config(config, timestamp()).unwrap();
    assert_eq!(
        rx.try_recv().unwrap(),
        KnotActuatorMessage::ConfigApplied(KnotActuatorConfigApplied {
            actuator_id,
            version: 1,
        })
    );
    let KnotActuatorMessage::RuntimeStatus { actuators } = rx.try_recv().unwrap() else {
        panic!("expected actuator status");
    };
    assert_eq!(actuators[0].actuator_id, actuator_id);
    runtime.observe_actuator_sensor_device_value("probe", 41.0, timestamp());
    assert_eq!(
        rx.try_recv().unwrap(),
        KnotActuatorMessage::StateChanged(KnotActuatorStateChanged {
            actuator_id,
            rule_id: ActuatorRuleId::from_bytes([5; 16]),
            sensor_id,
            sensor_value: 41.0,
            active: true,
        })
    );
}

#[cfg(feature = "knot-nostd-runtime")]
#[test]
fn actuator_commands_stay_local_and_rejections_keep_their_reason() {
    let actuator_id = ActuatorId::from_bytes([4; 16]);
    let command = ActuatorMessage::AddActuator(AddActuator {
        config: actuator_config(actuator_id, 17),
    });
    assert_eq!(knot_actuator_message(&command), None);

    let rejection = ConfigRejected {
        actuator_id,
        version: 1,
        reason: "stale configuration".into(),
    };
    let event = ActuatorMessage::ConfigRejected(rejection.clone());
    assert_eq!(
        knot_actuator_message(&event),
        Some(KnotActuatorMessage::ConfigRejected(rejection))
    );
}
