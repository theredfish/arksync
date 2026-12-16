// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use arksync_ids::{ActuatorId, ActuatorRuleId, SensorId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct ActuatorStateChanged {
    pub config_id: ActuatorId,
    pub actuator_id: ActuatorId,
    pub rule_id: ActuatorRuleId,
    pub sensor_id: SensorId,
    pub sensor_value: f64,
    pub active: bool,
}
