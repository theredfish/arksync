// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::config::CONFIG;
use crate::infrastructure::store::{
    hub as hub_store, knot as knot_store, HubRecord, KnotRecord, SystemUserRecord,
};
use sqlx::PgTransaction;

pub async fn setup_local_station(txn: &mut PgTransaction<'_>) -> Result<(), sqlx::Error> {
    let user = SystemUserRecord {
        id: CONFIG.local_system_user_id,
        username: CONFIG.local_system_username.clone(),
        password: CONFIG.local_system_password.clone(),
    };
    let hub = HubRecord {
        id: CONFIG.local_hub_id,
        user_id: CONFIG.local_system_user_id,
        name: CONFIG.local_hub_name.clone(),
        hardware_uid: CONFIG.local_hub_hardware_uid.clone(),
    };
    let knot = KnotRecord {
        id: CONFIG.local_knot_id,
        hub_id: CONFIG.local_hub_id,
        name: CONFIG.local_knot_name.clone(),
        hardware_uid: CONFIG.local_knot_hardware_uid.clone(),
        role: "local_hub".to_string(),
        status: "awake".to_string(),
        next_cfg_version: 1,
        cfg_version: None,
        next_cfg_status: knot_store::KnotConfigStatus::Pending,
        next_cfg_error: None,
    };

    hub_store::upsert_system_user(&mut **txn, &user).await?;
    hub_store::upsert_station_hub(&mut **txn, &hub).await?;
    knot_store::upsert_station_knot(&mut **txn, &knot).await
}
