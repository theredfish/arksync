// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use serde::{Deserialize, Serialize};

use super::{KnotAck, KnotActuatorMessage, KnotControlMessage, KnotSensorMessage};
use crate::ArkSyncEnvelope;

/// Versioned message envelope exchanged between a Hub and a Knot.
pub type KnotEnvelope = ArkSyncEnvelope<KnotMessage>;

/// How the sender and receiver handle delivery. A sensor reading, for example,
/// can be sent as either a CON or a NON with the same [`KnotPayload`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum KnotMessage {
    /// Confirmable (CON). The sender retries the same envelope until it
    /// receives an ACK reporting success or a terminal rejection.
    Con(KnotPayload),
    /// Non-confirmable (NON). The sender sends once and expects no reply.
    /// The Hub can still persist the readings and detect duplicates.
    Non(KnotPayload),
    /// Acknowledgement (ACK). The envelope has its own ID. [`KnotAck::event_id`]
    /// identifies the CON it answers. An ACK never requires another ACK.
    /// After [`KnotAck::Hello`], the Knot reports the configuration outcome in a new CON.
    Ack(KnotAck),
}

impl KnotMessage {
    /// Stable text label for the delivery kind, independent of the payload.
    /// Postcard encodes the enum tag on the wire, so these labels add no bytes.
    pub const fn delivery_kind_name(&self) -> &'static str {
        match self {
            Self::Con(_) => "con",
            Self::Non(_) => "non",
            Self::Ack(_) => "ack",
        }
    }

    pub fn requires_ack(&self) -> bool {
        matches!(self, Self::Con(_))
    }

    pub fn payload(&self) -> Option<&KnotPayload> {
        match self {
            Self::Con(payload) | Self::Non(payload) => Some(payload),
            Self::Ack(_) => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum KnotPayload {
    Control(KnotControlMessage),
    Sensor(KnotSensorMessage),
    Actuator(KnotActuatorMessage),
}

impl From<KnotControlMessage> for KnotMessage {
    fn from(message: KnotControlMessage) -> Self {
        Self::Con(KnotPayload::Control(message))
    }
}

impl From<KnotSensorMessage> for KnotMessage {
    fn from(message: KnotSensorMessage) -> Self {
        Self::Con(KnotPayload::Sensor(message))
    }
}

impl From<KnotActuatorMessage> for KnotMessage {
    fn from(message: KnotActuatorMessage) -> Self {
        Self::Con(KnotPayload::Actuator(message))
    }
}

impl From<KnotAck> for KnotMessage {
    fn from(ack: KnotAck) -> Self {
        Self::Ack(ack)
    }
}
