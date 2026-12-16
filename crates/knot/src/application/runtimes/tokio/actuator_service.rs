// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use arksync_actuator::application::protocol::ActuatorMessage;
use arksync_actuator::relay::{RelayDriver, RelayState, MIST_RELAY};
use arksync_event_router::{EventEnvelope, EventHandlerError, EventRouter};
use arksync_protocol::knot::KnotConfig;
use arksync_utils::time::now_utc_micros;
use tokio::sync::mpsc;

use crate::application::{knot_actuator_message, KnotRuntime, KnotSessionHandle};

pub enum TokioKnotActuatorInput {
    ApplyConfig(KnotConfig),
    SensorValue { device_uid: String, value: f64 },
}

pub struct TokioKnotActuatorService {
    event_rx: mpsc::Receiver<TokioKnotActuatorInput>,
    session: KnotSessionHandle,
}

impl TokioKnotActuatorService {
    pub fn new(
        event_rx: mpsc::Receiver<TokioKnotActuatorInput>,
        session: KnotSessionHandle,
    ) -> Self {
        Self { event_rx, session }
    }

    pub async fn run(mut self) {
        let relay_driver = local_relay_driver();
        let mut router = EventRouter::new();
        router.subscribe(move |event: &EventEnvelope<ActuatorMessage>| {
            apply_local_actuator_state(relay_driver.as_ref(), &event.payload);
            Ok(())
        });
        router.subscribe(move |event: &EventEnvelope<ActuatorMessage>| {
            let Some(message) = knot_actuator_message(event.payload.clone()) else {
                return Ok(());
            };
            self.session
                .try_publish_at(message.into(), event.occurred_at)
                .map_err(|error| {
                    log::warn!("Knot could not queue actuator report: {error}");
                    EventHandlerError::Rejected
                })
        });
        let mut runtime = KnotRuntime::new().with_actuator_event_publisher(router.publisher());
        while let Some(input) = self.event_rx.recv().await {
            match input {
                TokioKnotActuatorInput::ApplyConfig(config) => {
                    if let Err(error) = runtime.apply_actuator_config(config, now_utc_micros()) {
                        log::warn!("Knot rejected actuator configuration: {error:?}");
                    }
                }
                TokioKnotActuatorInput::SensorValue { device_uid, value } => {
                    runtime.observe_actuator_sensor_device_value(
                        &device_uid,
                        value,
                        now_utc_micros(),
                    );
                }
            }
        }
    }
}

fn local_relay_driver() -> Option<RelayDriver> {
    match RelayDriver::new(MIST_RELAY) {
        Ok(driver) => {
            log::info!(
                "Local Knot opened relay driver relay_id={} gpio_bcm_pin={} active_low={}",
                MIST_RELAY.id,
                MIST_RELAY.gpio_bcm_pin,
                MIST_RELAY.active_low
            );
            Some(driver)
        }
        Err(err) => {
            log::error!("Local Knot failed to open relay driver: {err:?}");
            None
        }
    }
}

fn apply_local_actuator_state(relay_driver: Option<&RelayDriver>, event: &ActuatorMessage) {
    let ActuatorMessage::ActuatorStateChanged(state) = event else {
        return;
    };
    let Some(relay_driver) = relay_driver else {
        log::error!(
            "Local Knot cannot apply relay state because the relay driver is unavailable actuator_id={} rule_id={} active={}",
            state.actuator_id,
            state.rule_id,
            state.active
        );
        return;
    };

    // MVP: the local runtime has a single known relay on GPIO17. Once actuator
    // configs carry enough driver registry information, this should resolve the
    // driver from the applied actuator config instead of using MIST_RELAY.
    log::info!(
        "Local Knot applying relay state actuator_id={} rule_id={} sensor_value={} active={}",
        state.actuator_id,
        state.rule_id,
        state.sensor_value,
        state.active
    );
    match relay_driver.apply(RelayState::new(MIST_RELAY, state.active)) {
        Ok(()) => {
            log::info!(
                "Local Knot applied relay state actuator_id={} rule_id={} active={}",
                state.actuator_id,
                state.rule_id,
                state.active
            );
        }
        Err(err) => {
            log::error!("Local Knot failed to apply relay state: {err:?}");
        }
    }
}
