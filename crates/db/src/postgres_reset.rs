// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use sqlx::{Executor, PgPool};

pub async fn reset_public_schema(pool: &PgPool) -> eyre::Result<()> {
    pool.execute(
        r#"
        drop schema if exists public cascade;
        create schema public;
        "#,
    )
    .await?;

    crate::migrate(pool).await
}
