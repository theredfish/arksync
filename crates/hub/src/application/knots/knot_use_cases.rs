// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::application::{knot_protocol_config_for_hardware_uid, HubKnotError};
use crate::config::CONFIG;
use crate::domain::{Knot, KnotRole, KnotStatus, NewKnot};
use crate::infrastructure::store::knot as knot_store;
use arksync_protocol::knot::{KnotConfig as ProtocolKnotConfig, KnotHello as ProtocolKnotHello};
use arksync_utils::uuid::new_v4;
use sqlx::{PgExecutor, PgTransaction};

pub async fn list_knots(executor: impl PgExecutor<'_>) -> Result<Vec<Knot>, HubKnotError> {
    Ok(knot_store::list_station_knots(executor).await?)
}

pub async fn register_knot_hello(
    txn: &mut PgTransaction<'_>,
    hello: &ProtocolKnotHello,
) -> Result<ProtocolKnotConfig, HubKnotError> {
    ensure_station_knot_for_hardware_uid(txn, &hello.hardware_uid).await?;
    Ok(knot_protocol_config_for_hardware_uid(txn, &hello.hardware_uid).await?)
}

async fn ensure_station_knot_for_hardware_uid(
    txn: &mut PgTransaction<'_>,
    hardware_uid: &str,
) -> Result<Knot, HubKnotError> {
    let role = if hardware_uid == CONFIG.local_knot_hardware_uid {
        KnotRole::LocalHub
    } else {
        KnotRole::RemoteKnot
    };
    let knot = NewKnot {
        id: new_v4().into(),
        hub_id: CONFIG.local_hub_id.into(),
        name: default_knot_name(hardware_uid),
        hardware_uid: hardware_uid.to_string(),
        role,
        status: KnotStatus::Awake,
    };

    Ok(knot_store::find_or_insert_station_knot_by_hardware_uid(txn, &knot).await?)
}

fn default_knot_name(hardware_uid: &str) -> String {
    if hardware_uid == CONFIG.local_knot_hardware_uid {
        return CONFIG.local_knot_name.clone();
    }

    format!("ArkSync knot {hardware_uid}")
}
