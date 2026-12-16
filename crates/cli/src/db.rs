// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use clap::Subcommand;

#[derive(Debug, Subcommand)]
pub enum DbCommand {
    Reset,
}

impl DbCommand {
    pub async fn exec(&self) -> eyre::Result<()> {
        match self {
            Self::Reset => reset_db().await,
        }
    }
}

async fn reset_db() -> eyre::Result<()> {
    arksync_db::CONFIG.load()?;
    arksync_hub::config::CONFIG.load()?;
    let pool = arksync_db::pool();
    arksync_db::reset_public_schema(pool).await?;
    let mut txn = pool.begin().await?;
    arksync_hub::setup_local_station(&mut txn).await?;
    txn.commit().await?;

    Ok(())
}
