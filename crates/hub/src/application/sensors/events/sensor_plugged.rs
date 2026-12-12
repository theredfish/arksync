// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::application::HubService;
use arksync_event_router::Timestamp;
use arksync_knot::domain::KnotEventSource;
use arksync_sensor::serial_port::SerialPortMetadata;

pub(super) fn handle_sensor_plugged(
    hub: &mut HubService,
    source: KnotEventSource,
    metadata: SerialPortMetadata,
    observed_at: Timestamp,
    received_at: Timestamp,
) {
    hub.observe_serial_sensor(source, metadata, observed_at, received_at);
}
