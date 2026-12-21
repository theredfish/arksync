// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use alloc::vec::Vec;
pub use arksync_device_model::actuator::{
    ActuatorRuntimeStatus as KnotActuatorStatus, ActuatorStateChanged as KnotActuatorStateChanged,
    ConfigApplied as KnotActuatorConfigApplied, ConfigRejected as KnotActuatorConfigRejected,
};
use serde::{Deserialize, Serialize};

/// Reports from the Knot's actuator service. The Hub sends settings in `KnotConfig`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum KnotActuatorMessage {
    ConfigApplied(KnotActuatorConfigApplied),
    ConfigRejected(KnotActuatorConfigRejected),
    RuntimeStatus { actuators: Vec<KnotActuatorStatus> },
    StateChanged(KnotActuatorStateChanged),
}
