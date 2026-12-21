// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use arksync_actuator::application::protocol::ActuatorMessage;
use arksync_protocol::knot::KnotActuatorMessage;

/// Map observations to the wire contract. Local commands never leave the Knot.
pub fn knot_actuator_message(event: ActuatorMessage) -> Option<KnotActuatorMessage> {
    Some(match event {
        ActuatorMessage::ConfigApplied(applied) => KnotActuatorMessage::ConfigApplied {
            actuator_id: applied.actuator_id,
            version: applied.version,
        },
        ActuatorMessage::ConfigRejected(rejected) => KnotActuatorMessage::ConfigRejected {
            actuator_id: rejected.actuator_id,
            version: rejected.version,
            reason: rejected.reason,
        },
        ActuatorMessage::RuntimeStatus(snapshot) => KnotActuatorMessage::RuntimeStatus {
            actuators: snapshot.actuators,
        },
        ActuatorMessage::ActuatorStateChanged(state) => KnotActuatorMessage::StateChanged {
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
