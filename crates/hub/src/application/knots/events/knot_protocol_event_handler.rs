// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use arksync_event_router::{EventEnvelope, EventId};
use arksync_protocol::knot::{
    KnotAck, KnotControlMessage, KnotEnvelope, KnotMessage, KnotPayload, KnotRejectionReason,
    KnotSensorMessage,
};
use arksync_protocol::ArkSyncActor;
use chrono::{DateTime, Utc};
use eyre::{Result, WrapErr};
use sqlx::PgPool;

use crate::application::{handle_actuator_runtime_event, register_knot_hello, HubActuatorError};
use crate::application::{HubSensorEventEnvelope, SensorRegistry};
use crate::config::CONFIG;
use crate::infrastructure::store::{
    knot_store, record_knot_message_receipt, save_knot_message_response, KnotMessageReceiptOutcome,
};

use super::knot_sensor_protocol::{handle_knot_sensor_protocol, InvalidSensorPayload};

pub struct KnotProtocolEventResult {
    pub response: Option<KnotEnvelope>,
    pub sensor_events: Vec<HubSensorEventEnvelope>,
    /// Accepted only after all durable effects have committed.
    pub accepted: bool,
    /// A received ACK whose result was committed; its request may now leave the outbox.
    pub acknowledged: Option<KnotAck>,
}

pub async fn handle_knot_protocol_event(
    pool: &PgPool,
    event: &KnotEnvelope,
    response_event_id: EventId,
    responded_at: DateTime<Utc>,
    received_at: DateTime<Utc>,
    sensor_registry: &mut SensorRegistry,
) -> Result<KnotProtocolEventResult> {
    let reject = |reason| rejected(event, response_event_id, responded_at, reason);
    let ArkSyncActor::Knot { hardware_uid } = &event.source else {
        return Ok(reject(KnotRejectionReason::InvalidPayload));
    };
    let payload = event.payload.payload();
    if let Some(KnotPayload::Control(KnotControlMessage::Heartbeat)) = payload {
        return match knot_store::knot_by_hardware_uid(pool, hardware_uid).await {
            Ok(_) => Ok(accepted(event, response_event_id, responded_at)),
            Err(knot_store::KnotStoreError::NotFound) => {
                Ok(reject(KnotRejectionReason::InvalidPayload))
            }
            Err(error) => Err(eyre::eyre!(
                "failed to identify heartbeat source: {error:?}"
            )),
        };
    }
    if let Some(KnotPayload::Control(KnotControlMessage::Hello(hello))) = payload {
        if hello.hardware_uid != *hardware_uid {
            return Ok(reject(KnotRejectionReason::InvalidPayload));
        }
    }
    // Hello needs a configuration response; config results need durable confirmation.
    if matches!(event.payload, KnotMessage::Non(KnotPayload::Control(_))) {
        return Ok(reject(KnotRejectionReason::UnsupportedMessage));
    }
    if let Some(KnotPayload::Sensor(message)) = payload {
        let finite = match message {
            KnotSensorMessage::Provisioned(p) => p.sensor.firmware.is_none_or(f64::is_finite),
            KnotSensorMessage::ProvisioningConflict(p) => {
                p.sensor.firmware.is_none_or(f64::is_finite)
            }
            KnotSensorMessage::Measurements(batch) => batch
                .measurements
                .iter()
                .all(|m| m.value.is_finite() && m.sensor.firmware.is_none_or(f64::is_finite)),
            _ => true,
        };
        if !finite {
            return Ok(reject(KnotRejectionReason::InvalidPayload));
        }
    }
    let mut txn = pool
        .begin()
        .await
        .wrap_err("failed to begin Knot protocol transaction")?;
    match record_knot_message_receipt(&mut txn, event)
        .await
        .wrap_err("failed to record Knot message receipt")?
    {
        KnotMessageReceiptOutcome::Duplicate { response } => {
            txn.rollback().await?;
            return Ok(KnotProtocolEventResult {
                response,
                sensor_events: Vec::new(),
                accepted: true,
                acknowledged: match &event.payload {
                    KnotMessage::Ack(ack) => Some(ack.clone()),
                    _ => None,
                },
            });
        }
        KnotMessageReceiptOutcome::Conflict => {
            txn.rollback().await?;
            return Ok(reject(KnotRejectionReason::ConfigurationConflict));
        }
        KnotMessageReceiptOutcome::New => {}
    }
    let mut result = accepted(event, response_event_id, responded_at);
    let mut sensor_effects = None;
    match &event.payload {
        KnotMessage::Con(KnotPayload::Control(KnotControlMessage::Hello(hello))) => {
            let config = register_knot_hello(&mut txn, hello)
                .await
                .wrap_err("failed to register Knot Hello")?;
            if !knot_store::insert_knot_config_delivery(&mut *txn, response_event_id, &config)
                .await?
            {
                return Err(eyre::eyre!(
                    "Hello configuration changed before it could be issued"
                ));
            }
            result.response = Some(response(
                response_event_id,
                responded_at,
                KnotAck::Hello {
                    event_id: event.id,
                    config,
                },
            ));
        }
        KnotMessage::Con(KnotPayload::Control(KnotControlMessage::ConfigApplied(applied))) => {
            if !knot_store::settle_knot_config_delivery(
                &mut txn,
                applied.event_id,
                hardware_uid,
                applied.config_version,
                None,
            )
            .await?
            {
                txn.rollback().await?;
                return Ok(reject(KnotRejectionReason::ConfigurationConflict));
            }
        }
        KnotMessage::Con(KnotPayload::Control(KnotControlMessage::ConfigRejected(rejected))) => {
            if !knot_store::settle_knot_config_delivery(
                &mut txn,
                rejected.event_id,
                hardware_uid,
                rejected.config_version,
                Some(&rejected.reason),
            )
            .await?
            {
                txn.rollback().await?;
                return Ok(reject(KnotRejectionReason::ConfigurationConflict));
            }
        }
        KnotMessage::Con(KnotPayload::Sensor(message))
        | KnotMessage::Non(KnotPayload::Sensor(message)) => {
            match handle_knot_sensor_protocol(
                &mut txn,
                event.id,
                hardware_uid,
                message,
                event.occurred_at,
                received_at,
                sensor_registry,
            )
            .await
            {
                Ok(effects) => sensor_effects = Some(effects),
                Err(error) if error.downcast_ref::<InvalidSensorPayload>().is_some() => {
                    txn.rollback().await?;
                    return Ok(reject(KnotRejectionReason::InvalidPayload));
                }
                Err(error) => return Err(error),
            }
        }
        KnotMessage::Con(KnotPayload::Actuator(message)) => {
            match handle_actuator_runtime_event(&mut txn, hardware_uid, message).await {
                Ok(()) => {}
                Err(HubActuatorError::InvalidReport) => {
                    txn.rollback().await?;
                    return Ok(reject(KnotRejectionReason::InvalidPayload));
                }
                Err(error) => return Err(error.into()),
            }
        }
        KnotMessage::Ack(ack) => {
            let (version, rejection) = match ack {
                KnotAck::ConfigApplied { config_version, .. } => (*config_version, None),
                KnotAck::ConfigRejected {
                    config_version,
                    reason,
                    ..
                } => (*config_version, Some(reason.clone())),
                KnotAck::Rejected { reason, .. } => {
                    let version = knot_store::knot_config_delivery_version(
                        &mut *txn,
                        ack.event_id(),
                        hardware_uid,
                    )
                    .await?;
                    let Some(version) = version.and_then(|v| u64::try_from(v).ok()) else {
                        txn.rollback().await?;
                        return Ok(reject(KnotRejectionReason::ConfigurationConflict));
                    };
                    if reason.is_retryable() {
                        // No terminal receipt: this request is still pending and may succeed later.
                        txn.rollback().await?;
                        result.acknowledged = Some(ack.clone());
                        return Ok(result);
                    }
                    (version, Some(format!("{reason:?}")))
                }
                _ => {
                    txn.rollback().await?;
                    return Ok(reject(KnotRejectionReason::UnsupportedMessage));
                }
            };
            if !knot_store::settle_knot_config_delivery(
                &mut txn,
                ack.event_id(),
                hardware_uid,
                version,
                rejection.as_deref(),
            )
            .await?
            {
                txn.rollback().await?;
                return Ok(reject(KnotRejectionReason::ConfigurationConflict));
            }
            result.acknowledged = Some(ack.clone());
        }
        _ => {
            txn.rollback().await?;
            return Ok(reject(KnotRejectionReason::UnsupportedMessage));
        }
    }
    save_knot_message_response(&mut *txn, event.id, result.response.as_ref()).await?;
    txn.commit()
        .await
        .wrap_err("failed to commit Knot protocol result")?;
    if let Some(effects) = sensor_effects {
        for (device_uid, sensor_id) in effects.remembered_sensors {
            sensor_registry.remember_sensor(effects.knot_id, device_uid, sensor_id);
        }
        result.sensor_events = effects.events;
    }
    Ok(result)
}

fn accepted(
    event: &KnotEnvelope,
    response_id: EventId,
    at: DateTime<Utc>,
) -> KnotProtocolEventResult {
    KnotProtocolEventResult {
        response: event
            .payload
            .requires_ack()
            .then(|| response(response_id, at, KnotAck::Processed { event_id: event.id })),
        sensor_events: Vec::new(),
        accepted: true,
        acknowledged: None,
    }
}

fn rejected(
    event: &KnotEnvelope,
    response_id: EventId,
    at: DateTime<Utc>,
    reason: KnotRejectionReason,
) -> KnotProtocolEventResult {
    KnotProtocolEventResult {
        response: event.payload.requires_ack().then(|| {
            response(
                response_id,
                at,
                KnotAck::Rejected {
                    event_id: event.id,
                    reason,
                },
            )
        }),
        sensor_events: Vec::new(),
        accepted: false,
        acknowledged: None,
    }
}

fn response(event_id: EventId, occurred_at: DateTime<Utc>, ack: KnotAck) -> KnotEnvelope {
    EventEnvelope::new_with_id(
        event_id,
        ArkSyncActor::Hub {
            hub_id: CONFIG.local_hub_id,
        },
        occurred_at,
        KnotMessage::Ack(ack),
    )
}
