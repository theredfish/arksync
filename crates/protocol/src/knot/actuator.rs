// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use alloc::{string::String, vec::Vec};
use serde::{Deserialize, Serialize};

/// Reports from the Knot's actuator service. The Hub sends settings in `KnotConfig`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum KnotActuatorMessage {
    ConfigApplied {
        config_id: String,
        version: u64,
    },
    ConfigRejected {
        config_id: String,
        version: u64,
        reason: String,
    },
    RuntimeStatus {
        actuators: Vec<KnotActuatorStatus>,
    },
    /// Decision made by a rule, independent of physical driver feedback.
    StateChanged {
        config_id: String,
        actuator_id: String,
        rule_id: String,
        sensor_id: String,
        sensor_value: f64,
        active: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnotActuatorStatus {
    pub config_id: String,
    pub version: u64,
    pub enabled: bool,
}
