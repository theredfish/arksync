// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::config::CONFIG;
use crate::domain::{KnotRole, KnotStatus, NewHub, NewKnot, User};
use crate::infrastructure::store::{hub as hub_store, knot as knot_store};
use sqlx::PgTransaction;

pub async fn setup_local_station(txn: &mut PgTransaction<'_>) -> Result<(), sqlx::Error> {
    let user = User::with_id(
        CONFIG.local_system_user_id,
        CONFIG.local_system_username.clone(),
        CONFIG.local_system_password.clone(),
    );
    let hub = NewHub {
        id: CONFIG.local_hub_id.into(),
        user_id: user.id(),
        name: CONFIG.local_hub_name.clone(),
        hardware_uid: CONFIG.local_hub_hardware_uid.clone(),
    };
    let knot = NewKnot {
        id: CONFIG.local_knot_id.into(),
        hub_id: hub.id,
        name: CONFIG.local_knot_name.clone(),
        hardware_uid: CONFIG.local_knot_hardware_uid.clone(),
        role: KnotRole::LocalHub,
        status: KnotStatus::Awake,
    };

    hub_store::upsert_system_user(&mut **txn, &user).await?;
    hub_store::upsert_station_hub(&mut **txn, &hub).await?;
    knot_store::upsert_station_knot(&mut **txn, &knot).await
}
