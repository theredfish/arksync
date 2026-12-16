// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use arksync_actuator::application::protocol::{
    ActuatorBackend, ActuatorConfig, ActuatorConnection, ActuatorDescriptor, ActuatorKind,
    ActuatorMessage, ActuatorProtocol, ActuatorRuleAssertion, ActuatorRuleConfig,
    ActuatorRuleEffect, GpioActuatorConnection,
};
use arksync_protocol::knot::{
    KnotActuatorBackend, KnotActuatorConfig, KnotActuatorConnection, KnotActuatorKind,
    KnotActuatorMessage, KnotActuatorProtocol, KnotActuatorRuleAssertion, KnotActuatorRuleEffect,
    KnotActuatorStatus,
};

pub(super) fn actuator_config(config: KnotActuatorConfig) -> ActuatorConfig {
    ActuatorConfig {
        config_id: config.config_id,
        version: config.version,
        enabled: config.enabled,
        device_uid: config.device_uid,
        actuator: ActuatorDescriptor {
            id: config.actuator.id,
            kind: match config.actuator.kind {
                KnotActuatorKind::Relay => ActuatorKind::Relay,
            },
            backend: match config.actuator.backend {
                KnotActuatorBackend::LinuxGpiod => ActuatorBackend::LinuxGpiod,
                KnotActuatorBackend::EspGpio => ActuatorBackend::EspGpio,
            },
            protocol: match config.actuator.protocol {
                KnotActuatorProtocol::Gpio => ActuatorProtocol::Gpio,
            },
            connection: match config.actuator.connection {
                KnotActuatorConnection::Gpio(connection) => {
                    ActuatorConnection::Gpio(GpioActuatorConnection {
                        pin: connection.pin,
                        pin_scheme: connection.pin_scheme,
                        active_low: connection.active_low,
                    })
                }
            },
            channels: config.actuator.channels,
            model: config.actuator.model,
        },
        rules: config
            .rules
            .into_iter()
            .map(|rule| ActuatorRuleConfig {
                rule_id: rule.rule_id,
                version: rule.version,
                enabled: rule.enabled,
                sensor_id: rule.sensor_id,
                assertion: match rule.assertion {
                    KnotActuatorRuleAssertion::GreaterThanOrEqual { threshold } => {
                        ActuatorRuleAssertion::GreaterThanOrEqual { threshold }
                    }
                },
                effect: match rule.effect {
                    KnotActuatorRuleEffect::SetActiveWhenMatched {
                        active_when_matched,
                        active_when_unmatched,
                    } => ActuatorRuleEffect::SetActiveWhenMatched {
                        active_when_matched,
                        active_when_unmatched,
                    },
                },
            })
            .collect(),
    }
}

/// Map observations to the wire contract. Local commands never leave the Knot.
pub fn knot_actuator_message(event: ActuatorMessage) -> Option<KnotActuatorMessage> {
    Some(match event {
        ActuatorMessage::ConfigApplied(applied) => KnotActuatorMessage::ConfigApplied {
            config_id: applied.config_id,
            version: applied.version,
        },
        ActuatorMessage::ConfigRejected(rejected) => KnotActuatorMessage::ConfigRejected {
            config_id: rejected.config_id,
            version: rejected.version,
            reason: rejected.reason,
        },
        ActuatorMessage::RuntimeStatus(status) => KnotActuatorMessage::RuntimeStatus {
            actuators: status
                .actuators
                .into_iter()
                .map(|actuator| KnotActuatorStatus {
                    config_id: actuator.config_id,
                    version: actuator.version,
                    enabled: actuator.enabled,
                })
                .collect(),
        },
        ActuatorMessage::ActuatorStateChanged(state) => KnotActuatorMessage::StateChanged {
            config_id: state.config_id,
            actuator_id: state.actuator_id,
            rule_id: state.rule_id,
            sensor_id: state.sensor_id,
            sensor_value: state.sensor_value,
            active: state.active,
        },
        ActuatorMessage::AddActuator(_)
        | ActuatorMessage::EnableActuator(_)
        | ActuatorMessage::DisableActuator(_)
        | ActuatorMessage::RemoveActuator(_) => return None,
    })
}
