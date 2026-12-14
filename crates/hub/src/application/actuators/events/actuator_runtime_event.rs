// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::application::HubActuatorError;
use crate::domain::ActuatorId;
use crate::infrastructure::store::{actuators, knot_store, ActuatorStoreError, KnotStoreError};
use arksync_protocol::knot::KnotActuatorMessage;
use sqlx::PgTransaction;

pub(crate) async fn handle_actuator_runtime_event(
    txn: &mut PgTransaction<'_>,
    hardware_uid: &str,
    event: &KnotActuatorMessage,
) -> Result<(), HubActuatorError> {
    let knot = match knot_store::station_knot_by_hardware_uid(&mut **txn, hardware_uid).await {
        Ok(knot) => knot,
        Err(KnotStoreError::NotFound) => return Err(HubActuatorError::InvalidReport),
        Err(error) => return Err(error.into()),
    };
    match event {
        KnotActuatorMessage::ConfigApplied { config_id, version } => {
            log::info!("Knot {hardware_uid} applied actuator config {config_id} version={version}");
        }
        KnotActuatorMessage::ConfigRejected {
            config_id,
            version,
            reason,
        } => {
            log::error!("Knot {hardware_uid} rejected actuator config {config_id} version={version} reason={reason}");
        }
        KnotActuatorMessage::StateChanged {
            actuator_id,
            rule_id,
            sensor_id,
            sensor_value,
            active,
            ..
        } => {
            if !sensor_value.is_finite() {
                return Err(HubActuatorError::InvalidReport);
            }
            log::info!("Knot {hardware_uid} actuator decision actuator_id={actuator_id} rule_id={rule_id} sensor_id={sensor_id} value={sensor_value} active={active}");
        }
        KnotActuatorMessage::RuntimeStatus { actuators } => {
            for actuator in actuators {
                let id = actuator
                    .config_id
                    .parse::<ActuatorId>()
                    .map_err(|_| HubActuatorError::InvalidReport)?;
                let version =
                    i64::try_from(actuator.version).map_err(|_| HubActuatorError::InvalidReport)?;
                match actuators::update_actuator_runtime_status(
                    &mut **txn,
                    knot.id,
                    id,
                    version,
                    actuator.enabled,
                )
                .await
                {
                    Ok(()) => {}
                    Err(ActuatorStoreError::NotFound) => {
                        return Err(HubActuatorError::InvalidReport)
                    }
                    Err(error) => return Err(error.into()),
                }
            }
        }
    }
    Ok(())
}
