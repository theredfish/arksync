// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use arksync_actuator::application::protocol::ActuatorMessage;
use arksync_protocol::knot::KnotActuatorMessage;

/// Map observations to the wire contract. Local commands never leave the Knot.
pub fn knot_actuator_message(event: &ActuatorMessage) -> Option<KnotActuatorMessage> {
    Some(match event {
        ActuatorMessage::ConfigApplied(applied) => KnotActuatorMessage::ConfigApplied(*applied),
        ActuatorMessage::ConfigRejected(rejected) => {
            KnotActuatorMessage::ConfigRejected(rejected.clone())
        }
        ActuatorMessage::RuntimeStatus(snapshot) => KnotActuatorMessage::RuntimeStatus {
            actuators: snapshot.actuators.clone(),
        },
        ActuatorMessage::ActuatorStateChanged(state) => KnotActuatorMessage::StateChanged(*state),
        ActuatorMessage::AddActuator(_)
        | ActuatorMessage::EnableActuator(_)
        | ActuatorMessage::DisableActuator(_)
        | ActuatorMessage::RemoveActuator(_) => return None,
    })
}
