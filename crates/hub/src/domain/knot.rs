// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::HubId;
use arksync_knot::domain::KnotId;
use arksync_utils::uuid::Uuid;
use sqlx::FromRow;

#[derive(Clone, Copy, Debug, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "knot_config_status", rename_all = "snake_case")]
pub enum KnotConfigStatus {
    Pending,
    Applied,
    Rejected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "station_knot_role", rename_all = "snake_case")]
pub enum KnotRole {
    LocalHub,
    RemoteKnot,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "station_knot_status", rename_all = "snake_case")]
pub enum KnotStatus {
    Awake,
    Sleeping,
    Unreachable,
}

/// Registration input. Configuration state belongs to the registered Knot.
#[derive(Clone, Debug)]
pub struct NewKnot {
    pub id: KnotId,
    pub hub_id: HubId,
    pub name: String,
    pub hardware_uid: String,
    pub role: KnotRole,
    pub status: KnotStatus,
}

#[derive(Clone, Debug, FromRow)]
pub struct Knot {
    #[sqlx(try_from = "Uuid")]
    pub id: KnotId,
    #[sqlx(try_from = "Uuid")]
    pub hub_id: HubId,
    pub name: String,
    pub hardware_uid: String,
    pub role: KnotRole,
    pub status: KnotStatus,
    /// Pending or rejected revision. None once the Knot is up to date.
    pub next_cfg_version: Option<i64>,
    /// Latest revision confirmed by the Knot. None before its first success.
    pub cfg_version: Option<i64>,
    pub next_cfg_status: KnotConfigStatus,
    pub next_cfg_error: Option<String>,
}
