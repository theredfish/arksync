// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use arksync_event_router::EventEnvelope;

use crate::ArkSyncActor;

/// Common envelope used by actor-specific ArkSync message contracts.
pub type ArkSyncEnvelope<Message> = EventEnvelope<Message, ArkSyncActor>;
