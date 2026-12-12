// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::application::{HubError, HubService};
use arksync_event_router::Timestamp;
use arksync_sensor::infrastructure::events::SensorEvent;

use super::sensor_plugged::handle_sensor_plugged;
use super::sensor_provisioning_conflict::handle_sensor_provisioning_conflict;
use super::HubSensorEventEnvelope;

impl HubService {
    pub fn handle_sensor_event(
        &mut self,
        event: HubSensorEventEnvelope,
        received_at: Timestamp,
    ) -> Result<(), HubError> {
        let source = event.source;
        let occurred_at = event.occurred_at;

        match event.payload {
            SensorEvent::SerialSensorPlugged(event) => {
                handle_sensor_plugged(self, source, event.metadata, occurred_at, received_at);
                Ok(())
            }
            SensorEvent::SensorMeasurementRecorded(measurement) => {
                log::debug!(
                    "Hub handled sensor measurement device_uid={} value={}",
                    measurement.device_uid,
                    measurement.measurement.value
                );

                Ok(())
            }
            SensorEvent::SensorProvisioned(provisioned) => {
                log::debug!(
                    "Hub handled provisioned sensor device_uid={}",
                    provisioned.device_uid
                );

                Ok(())
            }
            SensorEvent::SensorProvisioningConflict(conflict) => {
                handle_sensor_provisioning_conflict(&conflict);
                Ok(())
            }
        }
    }
}
