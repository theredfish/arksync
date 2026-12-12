// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use arksync_macros::UuidV4;
use arksync_utils::uuid::Uuid;
use serde::{Deserialize, Serialize};

#[derive(UuidV4)]
pub struct HubId([u8; 16]);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Hub {
    pub id: HubId,
}

pub struct NewHub {
    pub id: HubId,
    pub user_id: Uuid,
    pub name: String,
    pub hardware_uid: String,
}
