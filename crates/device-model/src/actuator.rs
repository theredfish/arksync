// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use alloc::{string::String, vec::Vec};
use arksync_ids::{ActuatorId, ActuatorRuleId, SensorId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ActuatorConfig {
    /// Revision of the settings and rules for `actuator.id`.
    pub version: u64,
    pub enabled: bool,
    pub device_uid: String,
    pub actuator: ActuatorDescriptor,
    pub rules: Vec<ActuatorRuleConfig>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActuatorDescriptor {
    pub id: ActuatorId,
    pub kind: ActuatorKind,
    pub backend: ActuatorBackend,
    pub protocol: ActuatorProtocol,
    pub connection: ActuatorConnection,
    pub channels: Option<i32>,
    pub model: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActuatorKind {
    Relay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActuatorBackend {
    LinuxGpiod,
    EspGpio,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActuatorProtocol {
    Gpio,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActuatorConnection {
    Gpio(GpioActuatorConnection),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GpioActuatorConnection {
    pub pin: u16,
    pub pin_scheme: Option<String>,
    pub active_low: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ActuatorRuleConfig {
    pub rule_id: ActuatorRuleId,
    pub version: u64,
    pub enabled: bool,
    pub sensor_id: SensorId,
    pub assertion: ActuatorRuleAssertion,
    pub effect: ActuatorRuleEffect,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum ActuatorRuleAssertion {
    GreaterThanOrEqual { threshold: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActuatorRuleEffect {
    SetActiveWhenMatched {
        active_when_matched: bool,
        active_when_unmatched: bool,
    },
}

impl ActuatorRuleAssertion {
    pub fn evaluate(&self, sensor_value: f64) -> bool {
        match self {
            Self::GreaterThanOrEqual { threshold } => sensor_value >= *threshold,
        }
    }
}

impl ActuatorRuleEffect {
    pub fn active_for_match(&self, matched: bool) -> bool {
        match self {
            Self::SetActiveWhenMatched {
                active_when_matched,
                active_when_unmatched,
            } => {
                if matched {
                    *active_when_matched
                } else {
                    *active_when_unmatched
                }
            }
        }
    }
}

/// Runtime status for one actuator configuration applied on a Knot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActuatorRuntimeStatus {
    /// Stable actuator identifier assigned by the Hub.
    pub actuator_id: ActuatorId,
    /// Configuration version currently applied by the Knot.
    pub version: u64,
    /// Whether this actuator is currently enabled in the runtime.
    pub enabled: bool,
}

/// The Knot applied the indicated revision to one actuator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigApplied {
    pub actuator_id: ActuatorId,
    pub version: u64,
}

/// The Knot rejected the indicated revision for one actuator.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigRejected {
    pub actuator_id: ActuatorId,
    pub version: u64,
    pub reason: String,
}

/// Decision made by a rule, independent of physical driver feedback.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ActuatorStateChanged {
    pub actuator_id: ActuatorId,
    pub rule_id: ActuatorRuleId,
    pub sensor_id: SensorId,
    pub sensor_value: f64,
    pub active: bool,
}
