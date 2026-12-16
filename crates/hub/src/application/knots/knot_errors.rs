// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::application::HubActuatorError;
use crate::infrastructure::store::{KnotMessageStoreError, KnotStoreError};

#[arksync_macros::error]
pub enum HubKnotError {
    KnotStore(KnotStoreError),
    KnotMessageStore(KnotMessageStoreError),
    HubActuator(HubActuatorError),
}
