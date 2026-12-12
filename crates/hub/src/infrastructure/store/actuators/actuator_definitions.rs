// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::ActuatorStoreError;
use crate::domain::{
    Actuator, ActuatorBackend, ActuatorConnection, ActuatorKind, ActuatorProtocol,
    GpioActuatorConnection,
};
use arksync_utils::uuid::Uuid;
use sqlx::FromRow;

#[derive(Clone, Debug, FromRow)]
pub(super) struct ActuatorRecord {
    pub id: Uuid,
    pub station_knot_id: Uuid,
    pub device_uid: String,
    pub display_name: Option<String>,
    pub kind: ActuatorKind,
    pub backend: ActuatorBackend,
    pub protocol: ActuatorProtocol,
    pub config_version: i64,
    pub enabled: bool,
    pub gpio_pin: Option<i32>,
    pub pin_scheme: Option<String>,
    pub active_low: bool,
    pub channels: Option<i32>,
    pub model: Option<String>,
}

impl TryFrom<ActuatorRecord> for Actuator {
    type Error = ActuatorStoreError;

    fn try_from(record: ActuatorRecord) -> Result<Self, Self::Error> {
        let connection = match record.protocol {
            ActuatorProtocol::Gpio => ActuatorConnection::Gpio(GpioActuatorConnection {
                pin: record
                    .gpio_pin
                    .and_then(|pin| u16::try_from(pin).ok())
                    .ok_or(ActuatorStoreError::InvalidGpioPin(record.id))?,
                pin_scheme: record.pin_scheme,
                active_low: record.active_low,
            }),
        };

        Ok(Self {
            id: record.id.into(),
            station_knot_id: record.station_knot_id.into(),
            device_uid: record.device_uid,
            display_name: record.display_name,
            kind: record.kind,
            backend: record.backend,
            protocol: record.protocol,
            connection,
            config_version: record.config_version,
            enabled: record.enabled,
            channels: record.channels,
            model: record.model,
        })
    }
}
