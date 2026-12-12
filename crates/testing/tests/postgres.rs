// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#[arksync_testing::test]
async fn reset_reapplies_the_application_migrations_to_the_supplied_database(
    pool: arksync_testing::PgPool,
) -> eyre::Result<()> {
    sqlx::query("create table public.reset_marker (id int)")
        .execute(&pool)
        .await?;

    arksync_db::reset_public_schema(&pool).await?;

    let marker_removed: bool =
        sqlx::query_scalar("select to_regclass('public.reset_marker') is null")
            .fetch_one(&pool)
            .await?;
    assert!(marker_removed);
    let applied: Vec<i64> =
        sqlx::query_scalar("select version from _sqlx_migrations where success order by version")
            .fetch_all(&pool)
            .await?;
    let expected: Vec<_> = arksync_db::up_migrations()
        .map(|migration| migration.version)
        .collect();
    assert_eq!(applied, expected);
    Ok(())
}
