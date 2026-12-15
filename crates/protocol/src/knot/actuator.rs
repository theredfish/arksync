// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use alloc::{string::String, vec::Vec};
use arksync_ids::{ActuatorId, ActuatorRuleId, SensorId};
use serde::{Deserialize, Serialize};

/// Reports from the Knot's actuator service. The Hub sends settings in `KnotConfig`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum KnotActuatorMessage {
    ConfigApplied {
        config_id: ActuatorId,
        version: u64,
    },
    ConfigRejected {
        config_id: ActuatorId,
        version: u64,
        reason: String,
    },
    RuntimeStatus {
        actuators: Vec<KnotActuatorStatus>,
    },
    /// Decision made by a rule, independent of physical driver feedback.
    StateChanged {
        config_id: ActuatorId,
        actuator_id: ActuatorId,
        rule_id: ActuatorRuleId,
        sensor_id: SensorId,
        sensor_value: f64,
        active: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnotActuatorStatus {
    pub config_id: ActuatorId,
    pub version: u64,
    pub enabled: bool,
}
