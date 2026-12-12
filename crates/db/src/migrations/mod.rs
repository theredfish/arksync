// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use sqlx::{migrate::Migration, PgPool};

static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./src/migrations/local");

pub fn up_migrations() -> impl Iterator<Item = &'static Migration> {
    MIGRATOR
        .iter()
        .filter(|migration| !migration.migration_type.is_down_migration())
}

pub async fn migrate(pool: &PgPool) -> eyre::Result<()> {
    crate::setup_pool(pool).await?;
    MIGRATOR.run(pool).await?;
    Ok(())
}
