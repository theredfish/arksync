// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

pub use arksync_device_model::sensor::SerialPortMetadata as SerialSensor;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KnotCommand {
    ListenSensor { sensor: SerialSensor },
    StopListeningSensor { sensor: SerialSensor },
}

pub trait KnotCommandHandler {
    type Error;

    fn handle(&mut self, command: KnotCommand) -> Result<(), Self::Error>;
}
