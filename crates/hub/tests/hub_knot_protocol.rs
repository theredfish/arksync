// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use arksync_event_router::{EventEnvelope, EventId, PostcardDecode, PostcardEncode};
use arksync_hub::infrastructure::store::knot_store;
use arksync_hub::{
    ensure_local_demo_temperature_relay_rule, handle_knot_protocol_event,
    knot_protocol_config_for_hardware_uid, list_knots, list_sensors, setup_local_station,
    ActuatorBackend, ActuatorKind, ActuatorProtocol, KnotConfigStatus, SensorRegistry,
};
use arksync_protocol::knot::{
    KnotAck, KnotActuatorMessage, KnotActuatorStatus, KnotCapabilities, KnotConfigApplied,
    KnotConfigRejected, KnotControlMessage, KnotEnvelope, KnotHello, KnotMeasurementUnit,
    KnotMessage, KnotPayload, KnotRejectionReason, KnotSensorConnection, KnotSensorDescriptor,
    KnotSensorKind, KnotSensorMeasurement, KnotSensorMeasurementBatch, KnotSensorMessage,
    KnotSensorProvisioned, KnotSerialPort,
};
use arksync_protocol::{decode_frame, encode_frame, ArkSyncActor};
use chrono::{DateTime, Utc};
use serde_json::json;
use sqlx::types::Json;

async fn assert_receipt(
    pool: &arksync_testing::PgPool,
    event: &KnotEnvelope,
    expected_kind: &str,
    expected_reply: Option<&KnotEnvelope>,
) -> eyre::Result<()> {
    let (kind, received, reply): (String, Json<KnotEnvelope>, Option<Json<KnotEnvelope>>) =
        sqlx::query_as(
            "select message_kind::text, received_envelope, response_envelope
             from knot_message_receipts where event_id = $1",
        )
        .bind(event.id.uuid_v4())
        .fetch_one(pool)
        .await?;
    assert_eq!(kind, expected_kind);
    assert_eq!(&received.0, event);
    assert_eq!(reply.as_deref(), expected_reply);
    Ok(())
}

fn timestamp(unix_millis: i64) -> DateTime<Utc> {
    DateTime::from_timestamp_millis(unix_millis).unwrap()
}

fn knot_event(
    event_id: EventId,
    hardware_uid: &str,
    message: impl Into<KnotMessage>,
) -> KnotEnvelope {
    EventEnvelope::new_with_id(
        event_id,
        ArkSyncActor::Knot {
            hardware_uid: hardware_uid.to_string(),
        },
        timestamp(1_780_000_000_000),
        message.into(),
    )
}

fn hello(event_id: EventId, hardware_uid: &str) -> KnotEnvelope {
    knot_event(
        event_id,
        hardware_uid,
        KnotControlMessage::Hello(KnotHello {
            hardware_uid: hardware_uid.to_string(),
            capabilities: KnotCapabilities {
                gpio: true,
                uart: true,
                i2c: false,
                atlas_scientific_ezo: true,
            },
            last_applied_config_version: None,
        }),
    )
}

const DEVICE_UID: &str = "rkfTHk12L9ZCY39z";

fn sensor_descriptor() -> KnotSensorDescriptor {
    KnotSensorDescriptor {
        hardware_uid: "DK0HFBFB".to_string(),
        kind: KnotSensorKind::Temperature,
        connection: KnotSensorConnection::Uart(KnotSerialPort {
            port_name: "/dev/ttyUSB0".to_string(),
            serial_number: "DK0HFBFB".to_string(),
            baud_rate: 9_600,
        }),
        firmware: Some(2.15),
    }
}

fn measurement(event_id: EventId, hardware_uid: &str) -> KnotEnvelope {
    EventEnvelope::new_with_id(
        event_id,
        ArkSyncActor::Knot {
            hardware_uid: hardware_uid.to_string(),
        },
        DateTime::from_timestamp_micros(1_780_000_000_000_123).unwrap(),
        KnotMessage::Con(KnotPayload::Sensor(KnotSensorMessage::Measurements(
            KnotSensorMeasurementBatch {
                measurements: vec![KnotSensorMeasurement {
                    device_uid: DEVICE_UID.to_string(),
                    sensor: sensor_descriptor(),
                    value: 28.8,
                    unit: KnotMeasurementUnit::Celsius,
                    measured_at: DateTime::from_timestamp_micros(1_779_999_999_500_456).unwrap(),
                }],
            },
        ))),
    )
}

#[test]
fn measurement_receipt_uses_unix_microseconds_for_both_timestamps() -> eyre::Result<()> {
    let event = measurement(EventId::from_bytes([1; 16]), "knot-1");
    let receipt = serde_json::to_value(&event)?;
    let measurements = &receipt["payload"]["Con"]["Sensor"]["Measurements"]["measurements"];

    assert_eq!(receipt["occurred_at"], 1_780_000_000_000_123_i64);
    assert_eq!(measurements[0]["measured_at"], 1_779_999_999_500_456_i64);
    assert_eq!(serde_json::from_value::<KnotEnvelope>(receipt)?, event);
    Ok(())
}

#[arksync_testing::test]
async fn duplicate_hello_registers_one_knot_and_returns_correlated_ack(
    pool: arksync_testing::PgPool,
) -> eyre::Result<()> {
    let hardware_uid = "test-knot-rpi-1";
    let hello_id = EventId::from_bytes([7; 16]);
    let mut txn = pool.begin().await?;
    setup_local_station(&mut txn).await?;
    txn.commit().await?;
    let mut sensor_registry = SensorRegistry::load(&pool).await?;
    let event = hello(hello_id, hardware_uid);

    let first = handle_knot_protocol_event(
        &pool,
        &event,
        EventId::from_bytes([8; 16]),
        timestamp(1_780_000_000_100),
        timestamp(1_780_000_000_100),
        &mut sensor_registry,
    )
    .await?
    .response
    .expect("Hello must produce a response");
    // Simulate a new session after the desired configuration has changed.
    let knot = knot_store::knot_by_hardware_uid(&pool, hardware_uid)
        .await
        .map_err(|error| eyre::eyre!("{error:?}"))?;
    knot_store::increment_knot_config_version(&pool, knot.id)
        .await
        .map_err(|error| eyre::eyre!("{error:?}"))?;
    sensor_registry = SensorRegistry::load(&pool).await?;
    let duplicate = handle_knot_protocol_event(
        &pool,
        &event,
        EventId::from_bytes([9; 16]),
        timestamp(1_780_000_000_200),
        timestamp(1_780_000_000_200),
        &mut sensor_registry,
    )
    .await?
    .response
    .expect("duplicate Hello must reproduce an ACK");

    let knots = list_knots(&pool).await?;
    let matching_knots = knots
        .iter()
        .filter(|knot| knot.hardware_uid == hardware_uid)
        .count();
    let receipt_count: i64 =
        sqlx::query_scalar("select count(*) from knot_message_receipts where event_id = $1")
            .bind(hello_id.uuid_v4())
            .fetch_one(&pool)
            .await?;

    assert_eq!(
        first, duplicate,
        "the exact original envelope must survive config changes and session restart"
    );
    let KnotMessage::Ack(KnotAck::Hello {
        event_id: first_ack_id,
        config: first_config,
    }) = first.payload
    else {
        panic!("expected Hello ACK");
    };
    let KnotMessage::Ack(KnotAck::Hello {
        event_id: duplicate_ack_id,
        config: duplicate_config,
    }) = duplicate.payload
    else {
        panic!("expected duplicate Hello ACK");
    };

    assert_eq!(matching_knots, 1);
    assert_eq!(receipt_count, 1);
    assert_eq!(first_ack_id, hello_id);
    assert_eq!(duplicate_ack_id, hello_id);
    assert_eq!(first_config, duplicate_config);

    Ok(())
}

#[arksync_testing::test]
async fn config_applied_updates_knot_state_once(pool: arksync_testing::PgPool) -> eyre::Result<()> {
    let hardware_uid = "test-knot-rpi-2";
    let mut txn = pool.begin().await?;
    setup_local_station(&mut txn).await?;
    txn.commit().await?;
    let mut sensor_registry = SensorRegistry::load(&pool).await?;
    let hello_event = hello(EventId::from_bytes([1; 16]), hardware_uid);
    handle_knot_protocol_event(
        &pool,
        &hello_event,
        EventId::from_bytes([2; 16]),
        timestamp(1_780_000_000_100),
        timestamp(1_780_000_000_100),
        &mut sensor_registry,
    )
    .await?;
    let applied_id = EventId::from_bytes([3; 16]);
    let applied_event = knot_event(
        applied_id,
        hardware_uid,
        KnotControlMessage::ConfigApplied(KnotConfigApplied {
            event_id: EventId::from_bytes([2; 16]),
            config_version: 1,
        }),
    );

    let response = handle_knot_protocol_event(
        &pool,
        &applied_event,
        EventId::from_bytes([4; 16]),
        timestamp(1_780_000_000_200),
        timestamp(1_780_000_000_200),
        &mut sensor_registry,
    )
    .await?
    .response
    .expect("ConfigApplied must be acknowledged");
    handle_knot_protocol_event(
        &pool,
        &applied_event,
        EventId::from_bytes([5; 16]),
        timestamp(1_780_000_000_300),
        timestamp(1_780_000_000_300),
        &mut sensor_registry,
    )
    .await?;
    let knot = list_knots(&pool)
        .await?
        .into_iter()
        .find(|knot| knot.hardware_uid == hardware_uid)
        .expect("Knot must exist");

    assert_eq!(knot.desired_cfg_status, KnotConfigStatus::Applied);
    assert_eq!(knot.cfg_version, Some(1));
    assert!(matches!(
        response.payload,
        KnotMessage::Ack(KnotAck::Processed { event_id })
            if event_id == applied_id
    ));

    Ok(())
}

#[arksync_testing::test]
async fn config_rejected_records_the_reason_and_is_acknowledged(
    pool: arksync_testing::PgPool,
) -> eyre::Result<()> {
    let hardware_uid = "test-knot-rpi-3";
    let mut txn = pool.begin().await?;
    setup_local_station(&mut txn).await?;
    txn.commit().await?;
    let mut sensor_registry = SensorRegistry::load(&pool).await?;
    handle_knot_protocol_event(
        &pool,
        &hello(EventId::from_bytes([10; 16]), hardware_uid),
        EventId::from_bytes([11; 16]),
        timestamp(1_780_000_000_100),
        timestamp(1_780_000_000_100),
        &mut sensor_registry,
    )
    .await?;
    let rejection_id = EventId::from_bytes([12; 16]);
    let rejection = knot_event(
        rejection_id,
        hardware_uid,
        KnotControlMessage::ConfigRejected(KnotConfigRejected {
            event_id: EventId::from_bytes([11; 16]),
            config_version: 1,
            reason: "GPIO 17 is unavailable".to_string(),
        }),
    );

    let response = handle_knot_protocol_event(
        &pool,
        &rejection,
        EventId::from_bytes([13; 16]),
        timestamp(1_780_000_000_200),
        timestamp(1_780_000_000_200),
        &mut sensor_registry,
    )
    .await?
    .response
    .expect("ConfigRejected must be acknowledged");
    let knot = list_knots(&pool)
        .await?
        .into_iter()
        .find(|knot| knot.hardware_uid == hardware_uid)
        .expect("Knot must exist");

    assert_eq!(knot.cfg_version, None);
    assert_eq!(knot.desired_cfg_version, 1);
    assert_eq!(knot.desired_cfg_status, KnotConfigStatus::Rejected);
    assert_eq!(
        knot.desired_cfg_error.as_deref(),
        Some("GPIO 17 is unavailable")
    );
    assert!(matches!(
        response.payload,
        KnotMessage::Ack(KnotAck::Processed { event_id })
            if event_id == rejection_id
    ));

    Ok(())
}

#[arksync_testing::test]
async fn measurement_reuses_provisioned_sensor_even_with_an_empty_registry(
    pool: arksync_testing::PgPool,
) -> eyre::Result<()> {
    let mut txn = pool.begin().await?;
    setup_local_station(&mut txn).await?;
    txn.commit().await?;
    let mut registry = SensorRegistry::default();
    let uid = "arksync-local-knot";
    let provisioned = knot_event(
        EventId::new(),
        uid,
        KnotMessage::Con(KnotPayload::Sensor(KnotSensorMessage::Provisioned(
            KnotSensorProvisioned {
                device_uid: DEVICE_UID.to_string(),
                sensor: sensor_descriptor(),
            },
        ))),
    );
    assert_processed(
        &process(&pool, &mut registry, &provisioned).await?,
        &provisioned,
    );
    let sensors = list_sensors(&pool).await?;
    assert_eq!(sensors.len(), 1);
    let sensor = &sensors[0];
    assert_eq!(sensor.device_uid, DEVICE_UID);
    assert_eq!(
        registry.sensor_id(sensor.knot_id, DEVICE_UID),
        Some(sensor.id)
    );

    let mut empty_registry = SensorRegistry::default();
    let event = measurement(EventId::new(), uid);
    assert_processed(&process(&pool, &mut empty_registry, &event).await?, &event);
    let latest = arksync_hub::load_latest_sensor_measurement(&pool)
        .await?
        .unwrap();
    assert_eq!(latest.sensor_id, sensor.id);
    assert_eq!(list_sensors(&pool).await?, sensors);
    Ok(())
}

#[arksync_testing::test]
async fn duplicate_measurement_batch_has_one_durable_effect(
    pool: arksync_testing::PgPool,
) -> eyre::Result<()> {
    let mut txn = pool.begin().await?;
    setup_local_station(&mut txn).await?;
    txn.commit().await?;
    let mut sensor_registry = SensorRegistry::load(&pool).await?;
    let measurement_id = EventId::from_bytes([6; 16]);
    let mut event = measurement(measurement_id, "arksync-local-knot");
    let first_measured_at = DateTime::from_timestamp_micros(1_779_996_000_000_456).unwrap();
    let second_measured_at = first_measured_at + chrono::TimeDelta::microseconds(1);
    let received_at = DateTime::from_timestamp_micros(1_780_000_000_100_789).unwrap();
    let KnotMessage::Con(KnotPayload::Sensor(KnotSensorMessage::Measurements(batch))) =
        &mut event.payload
    else {
        unreachable!();
    };
    batch.measurements[0].measured_at = first_measured_at;
    let mut later = batch.measurements[0].clone();
    later.measured_at = second_measured_at;
    batch.measurements.push(later);
    let mut buffer = [0; 512];
    let frame = encode_frame(&event, &mut buffer).expect("encode buffered measurements");
    let decoded: KnotEnvelope = decode_frame(frame).expect("decode buffered measurements");
    assert_eq!(decoded, event);

    let first = handle_knot_protocol_event(
        &pool,
        &decoded,
        EventId::from_bytes([7; 16]),
        received_at,
        received_at,
        &mut sensor_registry,
    )
    .await?;
    let duplicate = handle_knot_protocol_event(
        &pool,
        &event,
        EventId::from_bytes([8; 16]),
        timestamp(1_780_000_000_200),
        timestamp(1_780_000_000_200),
        &mut sensor_registry,
    )
    .await?;
    let timestamps: Vec<(DateTime<Utc>, DateTime<Utc>)> = sqlx::query_as(
        "select measured_at, received_at
         from sensor_measurements where event_id = $1 order by measured_at",
    )
    .bind(measurement_id.uuid_v4())
    .fetch_all(&pool)
    .await?;
    let sensor_count: i64 =
        sqlx::query_scalar("select count(*) from sensors where device_uid = $1")
            .bind(DEVICE_UID)
            .fetch_one(&pool)
            .await?;

    let latest = arksync_hub::load_latest_sensor_measurement(&pool)
        .await?
        .unwrap();
    assert_eq!(latest.measured_at, second_measured_at);
    assert_eq!(latest.received_at, received_at);
    let series = arksync_hub::load_latest_sensor_time_series(
        &pool,
        first_measured_at,
        second_measured_at,
        2,
    )
    .await?
    .unwrap();
    assert_eq!(series.sensor_id, latest.sensor_id);
    assert_eq!(series.points.len(), 2);
    assert_eq!(series.points[0].measured_at, first_measured_at);
    assert_eq!(series.points[1].measured_at, second_measured_at);

    // The sample one microsecond beyond the window must not consume the limit.
    let first_only =
        arksync_hub::load_latest_sensor_time_series(&pool, first_measured_at, first_measured_at, 1)
            .await?
            .unwrap();
    assert_eq!(first_only.points, series.points[..1]);

    assert_eq!(first.sensor_events.len(), 2);
    assert_eq!(first.sensor_events[0].occurred_at, first_measured_at);
    assert_eq!(first.sensor_events[1].occurred_at, second_measured_at);
    assert!(duplicate.sensor_events.is_empty());
    assert_eq!(duplicate.response, first.response);
    assert_receipt(&pool, &event, "con", first.response.as_ref()).await?;
    assert_eq!(
        timestamps,
        vec![
            (first_measured_at, received_at),
            (second_measured_at, received_at),
        ]
    );
    assert_eq!(sensor_count, 1);
    assert!(matches!(
        duplicate.response.map(|response| response.payload),
        Some(KnotMessage::Ack(KnotAck::Processed { event_id })) if event_id == measurement_id
    ));

    Ok(())
}

async fn process(
    pool: &arksync_testing::PgPool,
    registry: &mut SensorRegistry,
    event: &KnotEnvelope,
) -> eyre::Result<KnotEnvelope> {
    Ok(handle_knot_protocol_event(
        pool,
        event,
        EventId::new(),
        timestamp(0),
        timestamp(0),
        registry,
    )
    .await?
    .response
    .expect("expected protocol response"))
}

fn applied(uid: &str, command: &KnotEnvelope, version: u64) -> KnotEnvelope {
    knot_event(
        EventId::new(),
        uid,
        KnotControlMessage::ConfigApplied(KnotConfigApplied {
            event_id: command.id,
            config_version: version,
        }),
    )
}

fn rejected(uid: &str, command: &KnotEnvelope, version: u64) -> KnotEnvelope {
    knot_event(
        EventId::new(),
        uid,
        KnotControlMessage::ConfigRejected(KnotConfigRejected {
            event_id: command.id,
            config_version: version,
            reason: "pin unavailable".into(),
        }),
    )
}

fn assert_processed(response: &KnotEnvelope, request: &KnotEnvelope) {
    assert_eq!(
        response.payload,
        KnotMessage::Ack(KnotAck::Processed {
            event_id: request.id
        })
    );
}

#[arksync_testing::test]
async fn configuration_results_are_correlated_and_never_regress_state(
    pool: arksync_testing::PgPool,
) -> eyre::Result<()> {
    let mut txn = pool.begin().await?;
    setup_local_station(&mut txn).await?;
    txn.commit().await?;
    let mut registry = SensorRegistry::load(&pool).await?;
    let uid = "versioned-knot";
    let v1 = process(&pool, &mut registry, &hello(EventId::new(), uid)).await?;
    let other_v1 = process(&pool, &mut registry, &hello(EventId::new(), uid)).await?;
    let record = knot_store::knot_by_hardware_uid(&pool, uid)
        .await
        .map_err(|e| eyre::eyre!("{e:?}"))?;
    knot_store::increment_knot_config_version(&pool, record.id)
        .await
        .map_err(|e| eyre::eyre!("{e:?}"))?;
    let v2 = process(&pool, &mut registry, &hello(EventId::new(), uid)).await?;
    let other_v2 = process(&pool, &mut registry, &hello(EventId::new(), uid)).await?;

    // Version 1 can finish while 2 is pending, without claiming 2 is applied.
    let event = applied(uid, &v1, 1);
    assert_processed(&process(&pool, &mut registry, &event).await?, &event);
    let record = knot_store::knot_by_hardware_uid(&pool, uid)
        .await
        .map_err(|e| eyre::eyre!("{e:?}"))?;
    assert_eq!(record.cfg_version, Some(1));
    assert_eq!(record.desired_cfg_version, 2);
    assert_eq!(record.desired_cfg_status, KnotConfigStatus::Pending);

    let event = applied(uid, &v2, 2);
    assert_processed(&process(&pool, &mut registry, &event).await?, &event);
    for late in [
        applied(uid, &v1, 1),
        rejected(uid, &other_v1, 1),
        rejected(uid, &other_v2, 2),
    ] {
        assert_processed(&process(&pool, &mut registry, &late).await?, &late);
    }
    let delivery_status: KnotConfigStatus =
        sqlx::query_scalar("select status from knot_config_deliveries where event_id = $1")
            .bind(other_v2.id.uuid_v4())
            .fetch_one(&pool)
            .await?;
    assert_eq!(delivery_status, KnotConfigStatus::Rejected);
    // Unknown origin, wrong version, overflow, another Knot, and contradictory result.
    for invalid in [
        applied(uid, &hello(EventId::new(), uid), 2),
        applied(uid, &v2, 1),
        applied(uid, &v2, u64::MAX),
        applied("another-knot", &v2, 2),
        rejected(uid, &v2, 2),
    ] {
        let reply = process(&pool, &mut registry, &invalid).await?;
        assert_eq!(
            reply.payload,
            KnotMessage::Ack(KnotAck::Rejected {
                event_id: invalid.id,
                reason: KnotRejectionReason::ConfigurationConflict,
            })
        );
        let receipts: i64 =
            sqlx::query_scalar("select count(*) from knot_message_receipts where event_id = $1")
                .bind(invalid.id.uuid_v4())
                .fetch_one(&pool)
                .await?;
        assert_eq!(receipts, 0);
    }
    let record = knot_store::knot_by_hardware_uid(&pool, uid)
        .await
        .map_err(|e| eyre::eyre!("{e:?}"))?;
    assert_eq!(record.desired_cfg_version, 2);
    assert_eq!(record.cfg_version, Some(2));
    assert_eq!(record.desired_cfg_status, KnotConfigStatus::Applied);
    assert_eq!(record.desired_cfg_error, None);

    // A fresh Hello still receives the current snapshot when no upgrade is pending.
    let reconnect = process(&pool, &mut registry, &hello(EventId::new(), uid)).await?;
    let KnotMessage::Ack(KnotAck::Hello { config, .. }) = &reconnect.payload else {
        panic!("expected Hello ACK on reconnect");
    };
    assert_eq!(config.version, 2);
    process(&pool, &mut registry, &applied(uid, &reconnect, 2)).await?;

    // A rejected new version retains the last successfully applied version.
    knot_store::increment_knot_config_version(&pool, record.id)
        .await
        .map_err(|e| eyre::eyre!("{e:?}"))?;
    let v3 = process(&pool, &mut registry, &hello(EventId::new(), uid)).await?;
    let event = rejected(uid, &v3, 3);
    assert_processed(&process(&pool, &mut registry, &event).await?, &event);
    let record = knot_store::knot_by_hardware_uid(&pool, uid)
        .await
        .map_err(|e| eyre::eyre!("{e:?}"))?;
    assert_eq!(record.cfg_version, Some(2));
    assert_eq!(record.desired_cfg_version, 3);
    assert_eq!(record.desired_cfg_status, KnotConfigStatus::Rejected);
    assert_eq!(record.desired_cfg_error.as_deref(), Some("pin unavailable"));
    Ok(())
}

#[arksync_testing::test]
async fn startup_preserves_configuration_version_and_application_state(
    pool: arksync_testing::PgPool,
) -> eyre::Result<()> {
    let mut txn = pool.begin().await?;
    setup_local_station(&mut txn).await?;
    txn.commit().await?;
    let local = list_knots(&pool)
        .await?
        .into_iter()
        .find(|k| k.role == arksync_hub::KnotRole::LocalHub)
        .unwrap();
    assert_eq!(local.cfg_version, None);
    assert_eq!(local.desired_cfg_version, 1);
    assert_eq!(local.desired_cfg_status, KnotConfigStatus::Pending);
    let mut registry = SensorRegistry::load(&pool).await?;
    knot_store::increment_knot_config_version(&pool, local.id)
        .await
        .map_err(|e| eyre::eyre!("{e:?}"))?;
    let command = process(
        &pool,
        &mut registry,
        &hello(EventId::new(), &local.hardware_uid),
    )
    .await?;
    process(
        &pool,
        &mut registry,
        &applied(&local.hardware_uid, &command, 2),
    )
    .await?;
    for expected_status in [KnotConfigStatus::Applied, KnotConfigStatus::Rejected] {
        if expected_status == KnotConfigStatus::Rejected {
            knot_store::increment_knot_config_version(&pool, local.id)
                .await
                .map_err(|e| eyre::eyre!("{e:?}"))?;
            let command = process(
                &pool,
                &mut registry,
                &hello(EventId::new(), &local.hardware_uid),
            )
            .await?;
            process(
                &pool,
                &mut registry,
                &rejected(&local.hardware_uid, &command, 3),
            )
            .await?;
        }
        let before = knot_store::knot_by_hardware_uid(&pool, &local.hardware_uid)
            .await
            .map_err(|e| eyre::eyre!("{e:?}"))?;
        let mut txn = pool.begin().await?;
        setup_local_station(&mut txn).await?;
        txn.commit().await?;
        let after = knot_store::knot_by_hardware_uid(&pool, &local.hardware_uid)
            .await
            .map_err(|e| eyre::eyre!("{e:?}"))?;
        assert_eq!(after.desired_cfg_version, before.desired_cfg_version);
        assert_eq!(after.cfg_version, Some(2));
        assert_eq!(after.desired_cfg_status, expected_status);
        assert_eq!(after.desired_cfg_error, before.desired_cfg_error);
    }
    Ok(())
}

#[arksync_testing::test]
async fn invalid_batch_gets_terminal_rejection_and_rolls_back_every_effect(
    pool: arksync_testing::PgPool,
) -> eyre::Result<()> {
    let mut txn = pool.begin().await?;
    setup_local_station(&mut txn).await?;
    txn.commit().await?;
    let mut registry = SensorRegistry::load(&pool).await?;
    let mut event = measurement(EventId::new(), "arksync-local-knot");
    let KnotMessage::Con(KnotPayload::Sensor(KnotSensorMessage::Measurements(batch))) =
        &mut event.payload
    else {
        unreachable!()
    };
    let mut invalid = batch.measurements[0].clone();
    invalid.device_uid = "!".into();
    batch.measurements.push(invalid);
    let reply = process(&pool, &mut registry, &event).await?;
    assert_eq!(
        reply.payload,
        KnotMessage::Ack(KnotAck::Rejected {
            event_id: event.id,
            reason: KnotRejectionReason::InvalidPayload,
        })
    );
    for query in [
        "select count(*) from sensors",
        "select count(*) from sensor_measurements",
        "select count(*) from knot_message_receipts",
    ] {
        let count: i64 = sqlx::query_scalar(query).fetch_one(&pool).await?;
        assert_eq!(count, 0);
    }
    // A corrected message can register its sensor; no rolled-back ID leaked into the cache.
    let corrected = measurement(EventId::new(), "arksync-local-knot");
    assert_processed(
        &process(&pool, &mut registry, &corrected).await?,
        &corrected,
    );
    let unavailable = sqlx::postgres::PgPoolOptions::new()
        .connect_with((*pool.connect_options()).clone())
        .await?;
    unavailable.close().await;
    assert!(
        handle_knot_protocol_event(
            &unavailable,
            &corrected,
            EventId::new(),
            timestamp(0),
            timestamp(0),
            &mut registry
        )
        .await
        .is_err(),
        "database failures must remain retryable rather than becoming terminal rejections"
    );
    Ok(())
}

#[arksync_testing::test]
async fn concurrent_hello_duplicates_share_one_committed_reply(
    pool: arksync_testing::PgPool,
) -> eyre::Result<()> {
    let mut txn = pool.begin().await?;
    setup_local_station(&mut txn).await?;
    txn.commit().await?;
    let mut first_registry = SensorRegistry::load(&pool).await?;
    let mut second_registry = SensorRegistry::load(&pool).await?;
    let event = hello(EventId::new(), "concurrent-hello");
    let (first, second) = tokio::join!(
        handle_knot_protocol_event(
            &pool,
            &event,
            EventId::new(),
            timestamp(1),
            timestamp(1),
            &mut first_registry
        ),
        handle_knot_protocol_event(
            &pool,
            &event,
            EventId::new(),
            timestamp(2),
            timestamp(2),
            &mut second_registry
        ),
    );
    assert_eq!(first?.response, second?.response);
    let count: i64 =
        sqlx::query_scalar("select count(*) from knot_message_receipts where event_id = $1")
            .bind(event.id.uuid_v4())
            .fetch_one(&pool)
            .await?;
    assert_eq!(count, 1);
    Ok(())
}

#[arksync_testing::test]
async fn non_ingestion_is_silent_and_deduplicated(
    pool: arksync_testing::PgPool,
) -> eyre::Result<()> {
    let mut txn = pool.begin().await?;
    setup_local_station(&mut txn).await?;
    txn.commit().await?;
    let mut registry = SensorRegistry::load(&pool).await?;
    let mut event = measurement(EventId::new(), "arksync-local-knot");
    event.payload = KnotMessage::Non(event.payload.payload().unwrap().clone());
    let first = handle_knot_protocol_event(
        &pool,
        &event,
        EventId::new(),
        timestamp(1),
        timestamp(1),
        &mut registry,
    )
    .await?;
    let duplicate = handle_knot_protocol_event(
        &pool,
        &event,
        EventId::new(),
        timestamp(2),
        timestamp(2),
        &mut registry,
    )
    .await?;
    assert!(first.accepted);
    assert!(duplicate.accepted);
    assert!(first.response.is_none());
    assert!(duplicate.response.is_none());
    assert_receipt(&pool, &event, "non", None).await?;
    assert_eq!(first.sensor_events.len(), 1);
    assert!(duplicate.sensor_events.is_empty());
    let count: i64 =
        sqlx::query_scalar("select count(*) from sensor_measurements where event_id = $1")
            .bind(event.id.uuid_v4())
            .fetch_one(&pool)
            .await?;
    assert_eq!(count, 1);
    let mut invalid = hello(EventId::new(), "non-hello");
    invalid.payload = KnotMessage::Non(invalid.payload.payload().unwrap().clone());
    let result = handle_knot_protocol_event(
        &pool,
        &invalid,
        EventId::new(),
        timestamp(0),
        timestamp(0),
        &mut registry,
    )
    .await?;
    assert!(!result.accepted);
    assert!(result.response.is_none());
    assert!(!list_knots(&pool)
        .await?
        .iter()
        .any(|knot| knot.hardware_uid == "non-hello"));
    Ok(())
}

#[arksync_testing::test]
async fn conflicting_message_id_cannot_replay_an_unrelated_success(
    pool: arksync_testing::PgPool,
) -> eyre::Result<()> {
    let mut txn = pool.begin().await?;
    setup_local_station(&mut txn).await?;
    txn.commit().await?;
    let mut registry = SensorRegistry::load(&pool).await?;
    let original = measurement(EventId::new(), "arksync-local-knot");
    let first_reply = process(&pool, &mut registry, &original).await?;
    let mut changed = original.clone();
    let KnotMessage::Con(KnotPayload::Sensor(KnotSensorMessage::Measurements(batch))) =
        &mut changed.payload
    else {
        unreachable!()
    };
    batch.measurements[0].value = 99.0;
    for mut conflict in [changed, original.clone()] {
        if conflict == original {
            conflict.source = ArkSyncActor::Knot {
                hardware_uid: "other-knot".into(),
            };
        }
        assert_eq!(
            process(&pool, &mut registry, &conflict).await?.payload,
            KnotMessage::Ack(KnotAck::Rejected {
                event_id: original.id,
                reason: KnotRejectionReason::ConfigurationConflict
            })
        );
    }
    for invalid_number in [f64::NAN, f64::INFINITY] {
        let mut invalid = original.clone();
        let KnotMessage::Con(KnotPayload::Sensor(KnotSensorMessage::Measurements(batch))) =
            &mut invalid.payload
        else {
            unreachable!()
        };
        batch.measurements[0].sensor.firmware = Some(invalid_number);
        assert_eq!(
            process(&pool, &mut registry, &invalid).await?.payload,
            KnotMessage::Ack(KnotAck::Rejected {
                event_id: original.id,
                reason: KnotRejectionReason::InvalidPayload
            })
        );
    }
    assert_eq!(process(&pool, &mut registry, &original).await?, first_reply);
    let value: f64 =
        sqlx::query_scalar("select value from sensor_measurements where event_id = $1")
            .bind(original.id.uuid_v4())
            .fetch_one(&pool)
            .await?;
    assert_eq!(value, 28.8);
    Ok(())
}

#[arksync_testing::test]
async fn configure_ack_commits_its_result_without_producing_another_ack(
    pool: arksync_testing::PgPool,
) -> eyre::Result<()> {
    let mut txn = pool.begin().await?;
    setup_local_station(&mut txn).await?;
    txn.commit().await?;
    let mut registry = SensorRegistry::load(&pool).await?;
    let uid = "piggyback-config";
    let hello_ack = process(&pool, &mut registry, &hello(EventId::new(), uid)).await?;
    let KnotMessage::Ack(KnotAck::Hello { config, .. }) = hello_ack.payload else {
        unreachable!()
    };
    let command_id = EventId::new();
    assert!(knot_store::insert_knot_config_delivery(&pool, command_id, &config).await?);
    let mut event = knot_event(EventId::new(), uid, KnotControlMessage::Heartbeat);
    event.payload = KnotMessage::Ack(KnotAck::ConfigApplied {
        event_id: command_id,
        config_version: config.version,
    });
    for _ in 0..2 {
        let result = handle_knot_protocol_event(
            &pool,
            &event,
            EventId::new(),
            timestamp(0),
            timestamp(0),
            &mut registry,
        )
        .await?;
        assert!(result.accepted);
        assert_eq!(
            result.acknowledged.as_ref(),
            match &event.payload {
                KnotMessage::Ack(ack) => Some(ack),
                _ => None,
            }
        );
        assert!(
            result.response.is_none(),
            "an ACK must never be acknowledged"
        );
    }
    assert_receipt(&pool, &event, "ack", None).await?;
    let record = knot_store::knot_by_hardware_uid(&pool, uid)
        .await
        .map_err(|error| eyre::eyre!("{error:?}"))?;
    assert_eq!(record.cfg_version, Some(1));
    let mut invalid = event.clone();
    invalid.id = EventId::new();
    invalid.payload = KnotMessage::Ack(KnotAck::ConfigApplied {
        event_id: command_id,
        config_version: 999,
    });
    let result = handle_knot_protocol_event(
        &pool,
        &invalid,
        EventId::new(),
        timestamp(0),
        timestamp(0),
        &mut registry,
    )
    .await?;
    assert!(!result.accepted);
    assert!(result.acknowledged.is_none());
    assert!(result.response.is_none());
    Ok(())
}

#[test]
fn v1_actuator_reports_keep_their_postcard_bytes_and_receipt_json() -> eyre::Result<()> {
    let actuator_id = [1_u8; 16];
    let rule_id = [2_u8; 16];
    let sensor_id = [3_u8; 16];
    let reports = [
        (
            json!({"ConfigApplied": {"actuator_id": actuator_id, "version": 7}}),
            [&[0][..], &actuator_id, &[7]].concat(),
        ),
        (
            json!({"ConfigRejected": {"actuator_id": actuator_id, "version": 6, "reason": "stale"}}),
            [&[1][..], &actuator_id, &[6, 5], b"stale"].concat(),
        ),
        (
            json!({"StateChanged": {
                "actuator_id": actuator_id, "rule_id": rule_id, "sensor_id": sensor_id,
                "sensor_value": 41.0, "active": true
            }}),
            [
                &[3][..],
                &actuator_id,
                &rule_id,
                &sensor_id,
                &41.0_f64.to_le_bytes(),
                &[1],
            ]
            .concat(),
        ),
    ];
    for (json, bytes) in reports {
        let report = KnotActuatorMessage::decode_postcard(&bytes).unwrap();
        assert_eq!(serde_json::to_value(&report)?, json);
        let stored: KnotActuatorMessage = serde_json::from_value(json)?;
        assert_eq!(stored.encode_postcard(&mut [0; 64]).unwrap(), &bytes[..]);
    }
    Ok(())
}

#[arksync_testing::test]
async fn actuator_reports_are_scoped_to_the_knot_and_replayed_without_overwriting_state(
    pool: arksync_testing::PgPool,
) -> eyre::Result<()> {
    let mut txn = pool.begin().await?;
    setup_local_station(&mut txn).await?;
    txn.commit().await?;
    let mut registry = SensorRegistry::load(&pool).await?;
    let uid = "relay-knot";
    for peer in [uid, "other-knot"] {
        process(&pool, &mut registry, &hello(EventId::new(), peer)).await?;
    }
    process(&pool, &mut registry, &measurement(EventId::new(), uid)).await?;
    let sensor = list_sensors(&pool).await?.pop().unwrap();
    let mut txn = pool.begin().await?;
    let relay =
        ensure_local_demo_temperature_relay_rule(&mut txn, sensor.knot_id, sensor.id).await?;
    assert_eq!(relay.kind, ActuatorKind::Relay);
    assert_eq!(relay.backend, ActuatorBackend::LinuxGpiod);
    assert_eq!(relay.protocol, ActuatorProtocol::Gpio);
    knot_store::increment_knot_config_version(&mut *txn, sensor.knot_id).await?;
    let config = knot_protocol_config_for_hardware_uid(&mut txn, uid).await?;
    txn.commit().await?;
    assert_eq!(config.sensor_bindings[0].sensor_id, sensor.id);
    let relay_config = &config.actuator_configs[0];
    assert_eq!(relay_config.actuator.id, relay.id);
    assert_eq!(relay_config.rules[0].sensor_id, sensor.id);

    // Stored deliveries and duplicate replies use the original protocol JSON.
    let settings = serde_json::to_value(relay_config)?;
    assert_eq!(settings["actuator"]["kind"], "Relay");
    assert_eq!(settings["actuator"]["backend"], "LinuxGpiod");
    assert_eq!(settings["actuator"]["connection"]["Gpio"]["pin"], 17);
    assert_eq!(
        settings["rules"][0]["assertion"]["GreaterThanOrEqual"]["threshold"],
        40.0,
    );

    let status = |version, enabled| KnotActuatorStatus {
        actuator_id: relay_config.actuator.id,
        version,
        enabled,
    };
    let report = |source: &str, actuators| {
        knot_event(
            EventId::new(),
            source,
            KnotActuatorMessage::RuntimeStatus { actuators },
        )
    };
    let disabled = report(uid, vec![status(1, false)]);
    let mut buffer = [0; 256];
    let frame = encode_frame(&disabled, &mut buffer).unwrap();
    let decoded: KnotEnvelope = decode_frame(frame).unwrap();
    assert_eq!(decoded, disabled);
    let response = process(&pool, &mut registry, &decoded).await?;
    assert_processed(&response, &disabled);
    let read_status = || {
        sqlx::query_scalar::<_, String>("select status::text from actuators where id = $1")
            .bind(relay.id.uuid_v4())
            .fetch_one(&pool)
    };
    assert_eq!(read_status().await?, "disabled");

    for invalid in [
        report("other-knot", vec![status(1, true)]),
        report(uid, vec![status(1, true), status(2, false)]),
    ] {
        let reply = process(&pool, &mut registry, &invalid).await?;
        assert_eq!(
            reply.payload,
            KnotMessage::Ack(KnotAck::Rejected {
                event_id: invalid.id,
                reason: KnotRejectionReason::InvalidPayload,
            })
        );
        assert_eq!(read_status().await?, "disabled");
    }

    let enabled = report(uid, vec![status(1, true)]);
    assert_processed(&process(&pool, &mut registry, &enabled).await?, &enabled);
    assert_eq!(process(&pool, &mut registry, &disabled).await?, response);
    assert_eq!(read_status().await?, "active");
    Ok(())
}

#[arksync_testing::test]
async fn invalid_gpio_pins_cannot_become_relay_settings(
    pool: arksync_testing::PgPool,
) -> eyre::Result<()> {
    let mut txn = pool.begin().await?;
    setup_local_station(&mut txn).await?;
    let knot = list_knots(&mut *txn).await?.pop().unwrap();
    let id: arksync_utils::uuid::Uuid = sqlx::query_scalar(
        "insert into actuators (knot_id, device_uid, kind, backend, protocol)
         values ($1, 'bad-relay', 'relay', 'linux_gpiod', 'gpio') returning id",
    )
    .bind(knot.id.uuid_v4())
    .fetch_one(&mut *txn)
    .await?;
    for pin in [None, Some(65_536_i32)] {
        sqlx::query("update actuators set gpio_pin = $1 where id = $2")
            .bind(pin)
            .bind(id)
            .execute(&mut *txn)
            .await?;
        let error = knot_protocol_config_for_hardware_uid(&mut txn, &knot.hardware_uid)
            .await
            .unwrap_err();
        assert!(matches!(error,
            arksync_hub::HubActuatorError::ActuatorStore(
                arksync_hub::infrastructure::store::ActuatorStoreError::InvalidGpioPin(actuator_id)
            ) if actuator_id == id
        ));
    }
    txn.rollback().await?;
    Ok(())
}
