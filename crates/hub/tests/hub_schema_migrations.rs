// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use arksync_hub::infrastructure::store::SensorStoreError;
use arksync_hub::setup_local_station;
use arksync_utils::uuid::Uuid;

const RENAME_UP: &str =
    include_str!("../../db/src/migrations/local/20261215000000_rename_hubs_and_knots.up.sql");
const RENAME_DOWN: &str =
    include_str!("../../db/src/migrations/local/20261215000000_rename_hubs_and_knots.down.sql");

#[arksync_testing::test]
async fn hub_and_knot_rename_preserves_existing_links_in_both_directions(
    pool: arksync_testing::PgPool,
) -> eyre::Result<()> {
    let mut txn = pool.begin().await?;
    setup_local_station(&mut txn).await?;
    sqlx::raw_sql(
        r#"
        insert into sensors (knot_id, device_uid, kind, driver, protocol)
            select id, 'probe', 'temperature', 'atlas_scientific_ezo', 'uart' from knots;
        insert into actuators (knot_id, device_uid, kind, backend, protocol)
            select id, 'relay', 'relay', 'linux_gpiod', 'gpio' from knots;
        insert into knot_config_deliveries (event_id, knot_id, config)
            select gen_random_uuid(), id, '{"version":1}' from knots;
        "#,
    )
    .execute(&mut *txn)
    .await?;

    let links = r#"
        select h.id, k.id, s.id, a.id, d.event_id
        from hubs h
        join knots k on k.hub_id = h.id
        join sensors s on s.knot_id = k.id
        join actuators a on a.knot_id = k.id
        join knot_config_deliveries d on d.knot_id = k.id
    "#;
    let before: (Uuid, Uuid, Uuid, Uuid, Uuid) = sqlx::query_as(links).fetch_one(&mut *txn).await?;
    sqlx::raw_sql(RENAME_DOWN).execute(&mut *txn).await?;
    sqlx::raw_sql(RENAME_UP).execute(&mut *txn).await?;
    let after: (Uuid, Uuid, Uuid, Uuid, Uuid) = sqlx::query_as(links).fetch_one(&mut *txn).await?;
    assert_eq!(after, before);

    let duplicate = sqlx::query(
        "insert into sensors (knot_id, device_uid, kind, driver, protocol)
         select knot_id, device_uid, kind, driver, protocol from sensors",
    )
    .execute(&mut *txn)
    .await
    .unwrap_err();
    assert!(matches!(
        SensorStoreError::from(duplicate),
        SensorStoreError::AlreadyExists
    ));
    txn.rollback().await?;
    Ok(())
}
