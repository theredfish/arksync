// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use arksync_event_router::{EventEnvelope, EventId};
use arksync_ids::{ActuatorId, ActuatorRuleId, HubId, KnotId, SensorId};
use arksync_protocol::knot::{
    KnotAck, KnotCapabilities, KnotControlMessage, KnotEnvelope, KnotHello, KnotMessage,
    KnotPayload,
};
use arksync_protocol::{
    decode_frame, encode_frame, ArkSyncActor, Config, ProtocolFrameError, CONFIG,
};
use chrono::DateTime;

fn hello_envelope() -> KnotEnvelope {
    EventEnvelope::new_with_id(
        EventId::from_bytes([1; 16]),
        ArkSyncActor::Knot {
            hardware_uid: "knot-rpi-1".into(),
        },
        DateTime::from_timestamp_micros(1_779_840_000_123_456).unwrap(),
        KnotMessage::Con(KnotPayload::Control(KnotControlMessage::Hello(KnotHello {
            hardware_uid: "knot-rpi-1".into(),
            capabilities: KnotCapabilities {
                gpio: true,
                uart: true,
                i2c: false,
                atlas_scientific_ezo: true,
            },
            last_applied_config_version: Some(7),
        }))),
    )
}

#[test]
fn frame_round_trips_a_hello_message() {
    let envelope = hello_envelope();
    let mut buffer = [0; 256];

    let frame = encode_frame(&envelope, &mut buffer).unwrap();
    let decoded: KnotEnvelope = decode_frame(frame).unwrap();

    assert_eq!(&frame[..CONFIG.frame_magic.len()], CONFIG.frame_magic);
    assert_eq!(frame[CONFIG.frame_magic.len()], CONFIG.protocol_version);
    assert_eq!(decoded, envelope);
}

#[test]
fn heartbeat_and_its_correlated_ack_round_trip() {
    let mut envelope = hello_envelope();
    envelope.payload = KnotMessage::Con(KnotPayload::Control(KnotControlMessage::Heartbeat));
    let mut buffer = [0; 256];
    let frame = encode_frame(&envelope, &mut buffer).unwrap();
    assert_eq!(decode_frame::<KnotMessage>(frame).unwrap(), envelope);
    assert!(envelope.payload.requires_ack());

    let ack = KnotAck::Processed {
        event_id: envelope.id,
    };
    assert_eq!(ack.event_id(), envelope.id);
    envelope.source = ArkSyncActor::Hub {
        hub_id: HubId::from_bytes([2; 16]),
    };
    envelope.payload = KnotMessage::Ack(ack);
    let frame = encode_frame(&envelope, &mut buffer).unwrap();
    assert_eq!(decode_frame::<KnotMessage>(frame).unwrap(), envelope);
    assert!(!envelope.payload.requires_ack());
}

#[test]
fn v1_resource_ids_encode_as_sixteen_bytes_each_without_length_prefixes() {
    let ids = (
        HubId::from_bytes([1; 16]),
        KnotId::from_bytes([2; 16]),
        SensorId::from_bytes([3; 16]),
        ActuatorId::from_bytes([4; 16]),
        ActuatorRuleId::from_bytes([5; 16]),
    );
    let mut buffer = [0; 5 * 16];
    let encoded = postcard::to_slice(&ids, &mut buffer).unwrap();
    assert_eq!(&encoded[..16], ids.0.as_bytes());
    assert_eq!(&encoded[16..32], ids.1.as_bytes());
    assert_eq!(&encoded[32..48], ids.2.as_bytes());
    assert_eq!(&encoded[48..64], ids.3.as_bytes());
    assert_eq!(&encoded[64..], ids.4.as_bytes());
    assert_eq!(
        postcard::from_bytes::<(HubId, KnotId, SensorId, ActuatorId, ActuatorRuleId)>(encoded)
            .unwrap(),
        ids
    );
}

#[test]
fn hello_frame_has_a_stable_v1_representation() {
    let envelope = hello_envelope();
    let mut buffer = [0; 256];

    let frame = encode_frame(&envelope, &mut buffer).unwrap();

    assert_eq!(
        frame,
        &[
            65, 82, 75, 1, 1, 1, 1, 1, 1, 1, 65, 1, 129, 1, 1, 1, 1, 1, 1, 1, 1, 10, 107, 110, 111,
            116, 45, 114, 112, 105, 45, 49, 128, 137, 183, 175, 169, 176, 169, 6, 0, 0, 0, 10, 107,
            110, 111, 116, 45, 114, 112, 105, 45, 49, 1, 1, 0, 1, 1, 7,
        ]
    );
}

#[test]
fn frame_rejects_invalid_magic_and_version() {
    let envelope = hello_envelope();
    let mut buffer = [0; 256];
    let frame = encode_frame(&envelope, &mut buffer).unwrap();
    let mut invalid_magic = frame.to_vec();
    invalid_magic[0] = b'X';
    let mut invalid_version = frame.to_vec();
    invalid_version[CONFIG.frame_magic.len()] = CONFIG.protocol_version + 1;

    assert_eq!(
        decode_frame::<KnotMessage>(&invalid_magic),
        Err(ProtocolFrameError::InvalidFrameMagic)
    );
    assert_eq!(
        decode_frame::<KnotMessage>(&invalid_version),
        Err(ProtocolFrameError::UnsupportedVersion(
            CONFIG.protocol_version + 1
        ))
    );
}

#[test]
fn frame_rejects_a_short_buffer() {
    let envelope = hello_envelope();
    let header_len = CONFIG.frame_header_len();
    let mut buffer = [0; 16];

    let result = encode_frame(&envelope, &mut buffer[..header_len]);

    assert!(matches!(result, Err(ProtocolFrameError::Postcard(_))));
    assert_eq!(
        decode_frame::<KnotMessage>(&buffer[..header_len - 1]),
        Err(ProtocolFrameError::BufferTooSmall)
    );
}

#[test]
fn v1_config_defines_the_frame_format() {
    let config = Config::v1();

    assert_eq!(config.frame_magic, *b"ARK");
    assert_eq!(config.protocol_version, 1);
    assert_eq!(config.supported_versions, &[1]);
    assert!(config.supports_version(config.protocol_version));
}

#[test]
fn non_round_trips_without_requiring_acknowledgement() {
    let mut envelope = hello_envelope();
    envelope.payload = KnotMessage::Non(KnotPayload::Control(KnotControlMessage::Heartbeat));
    let mut buffer = [0; 256];
    let frame = encode_frame(&envelope, &mut buffer).unwrap();
    assert_eq!(decode_frame::<KnotMessage>(frame).unwrap(), envelope);
    assert!(!envelope.payload.requires_ack());
}

#[test]
fn documented_minimal_hello_matches_the_wire_format() {
    let envelope = EventEnvelope::new_with_id(
        EventId::from_bytes([0; 16]),
        ArkSyncActor::Knot {
            hardware_uid: "k1".into(),
        },
        DateTime::UNIX_EPOCH,
        KnotMessage::from(KnotControlMessage::Hello(KnotHello {
            hardware_uid: "k1".into(),
            capabilities: KnotCapabilities::default(),
            last_applied_config_version: None,
        })),
    );
    let mut buffer = [0; 128];
    assert_eq!(
        encode_frame(&envelope, &mut buffer).unwrap(),
        &[
            0x41, 0x52, 0x4b, 0x01, 0, 0, 0, 0, 0, 0, 0x40, 0, 0x80, 0, 0, 0, 0, 0, 0, 0, 1, 2,
            0x6b, 0x31, 0, 0, 0, 0, 2, 0x6b, 0x31, 0, 0, 0, 0, 0,
        ]
    );
}

#[test]
fn actuator_settings_and_rules_have_a_stable_v1_representation() {
    use arksync_protocol::knot::{
        KnotActuatorBackend, KnotActuatorConfig, KnotActuatorConnection, KnotActuatorDescriptor,
        KnotActuatorKind, KnotActuatorProtocol, KnotActuatorRule, KnotActuatorRuleAssertion,
        KnotActuatorRuleEffect, KnotGpioActuatorConnection,
    };
    let config = KnotActuatorConfig {
        version: 3,
        enabled: true,
        device_uid: "r1".into(),
        actuator: KnotActuatorDescriptor {
            id: ActuatorId::from_bytes([1; 16]),
            kind: KnotActuatorKind::Relay,
            backend: KnotActuatorBackend::EspGpio,
            protocol: KnotActuatorProtocol::Gpio,
            connection: KnotActuatorConnection::Gpio(KnotGpioActuatorConnection {
                pin: 17,
                pin_scheme: None,
                active_low: true,
            }),
            channels: Some(2),
            model: None,
        },
        rules: vec![KnotActuatorRule {
            rule_id: ActuatorRuleId::from_bytes([2; 16]),
            version: 7,
            enabled: true,
            sensor_id: SensorId::from_bytes([3; 16]),
            assertion: KnotActuatorRuleAssertion::GreaterThanOrEqual { threshold: 40.0 },
            effect: KnotActuatorRuleEffect::SetActiveWhenMatched {
                active_when_matched: true,
                active_when_unmatched: false,
            },
        }],
    };
    let mut buffer = [0; 128];
    let encoded = postcard::to_slice(&config, &mut buffer).unwrap();
    assert_eq!(
        encoded,
        &[
            3, 1, 2, 114, 49, 1, 1, 1, 1, 1, 1, 65, 1, 129, 1, 1, 1, 1, 1, 1, 1, 0, 1, 0, 0, 17, 0,
            1, 1, 4, 0, 1, 2, 2, 2, 2, 2, 2, 66, 2, 130, 2, 2, 2, 2, 2, 2, 2, 7, 1, 3, 3, 3, 3, 3,
            3, 67, 3, 131, 3, 3, 3, 3, 3, 3, 3, 0, 0, 0, 0, 0, 0, 0, 68, 64, 0, 1, 0,
        ]
    );
    assert_eq!(
        postcard::from_bytes::<KnotActuatorConfig>(encoded).unwrap(),
        config
    );
}
