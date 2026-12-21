// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use alloc::{string::String, vec::Vec};
pub use arksync_device_model::actuator::{
    ActuatorBackend as KnotActuatorBackend, ActuatorConfig as KnotActuatorConfig,
    ActuatorConnection as KnotActuatorConnection, ActuatorDescriptor as KnotActuatorDescriptor,
    ActuatorKind as KnotActuatorKind, ActuatorProtocol as KnotActuatorProtocol,
    ActuatorRuleAssertion as KnotActuatorRuleAssertion, ActuatorRuleConfig as KnotActuatorRule,
    ActuatorRuleEffect as KnotActuatorRuleEffect,
    GpioActuatorConnection as KnotGpioActuatorConnection,
};
use arksync_ids::{KnotId, SensorId};
use serde::{Deserialize, Serialize};

/// Complete versioned runtime configuration supplied by a Hub to one Knot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KnotConfig {
    pub version: u64,
    pub knot_id: KnotId,
    pub sensor_bindings: Vec<KnotSensorBinding>,
    pub actuator_configs: Vec<KnotActuatorConfig>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnotSensorBinding {
    pub sensor_id: SensorId,
    pub device_uid: String,
}
