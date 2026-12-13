// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use sqlx::{PgExecutor, PgTransaction};

use crate::domain::{Knot, NewKnot};
use arksync_knot::domain::KnotId;

#[arksync_macros::error]
pub enum KnotStoreError {
    NotFound,
    #[from(skip)]
    Database(sqlx::Error),
}

impl From<sqlx::Error> for KnotStoreError {
    fn from(err: sqlx::Error) -> Self {
        match err {
            sqlx::Error::RowNotFound => Self::NotFound,
            err => Self::Database(err),
        }
    }
}

pub async fn upsert_station_knot(
    executor: impl PgExecutor<'_>,
    knot: &NewKnot,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        insert into station_knots (
            id,
            station_hub_id,
            name,
            hardware_uid,
            role,
            status
        )
        values (
            $1,
            $2,
            $3,
            $4,
            $5,
            $6
        )
        on conflict (id) do update
        set
            station_hub_id = excluded.station_hub_id,
            name = excluded.name,
            hardware_uid = excluded.hardware_uid,
            role = excluded.role,
            status = excluded.status,
            deleted_at = null
        "#,
    )
    .bind(knot.id.uuid_v4())
    .bind(knot.hub_id.uuid_v4())
    .bind(&knot.name)
    .bind(&knot.hardware_uid)
    .bind(knot.role)
    .bind(knot.status)
    .execute(executor)
    .await?;

    Ok(())
}

pub async fn insert_station_knot(
    executor: impl PgExecutor<'_>,
    knot: &NewKnot,
) -> Result<Knot, KnotStoreError> {
    let knot = sqlx::query_as(
        r#"
        insert into station_knots (
            id,
            station_hub_id,
            name,
            hardware_uid,
            role,
            status
        )
        values (
            $1,
            $2,
            $3,
            $4,
            $5,
            $6
        )
        returning
            id,
            station_hub_id as hub_id,
            name,
            hardware_uid,
            role,
            status,
            desired_cfg_version,
            cfg_version,
            desired_cfg_status,
            desired_cfg_error
        "#,
    )
    .bind(knot.id.uuid_v4())
    .bind(knot.hub_id.uuid_v4())
    .bind(&knot.name)
    .bind(&knot.hardware_uid)
    .bind(knot.role)
    .bind(knot.status)
    .fetch_one(executor)
    .await?;

    Ok(knot)
}

pub async fn list_station_knots(
    executor: impl PgExecutor<'_>,
) -> Result<Vec<Knot>, KnotStoreError> {
    let knots = sqlx::query_as(
        r#"
        select
            id,
            station_hub_id as hub_id,
            name,
            hardware_uid,
            role,
            status,
            desired_cfg_version,
            cfg_version,
            desired_cfg_status,
            desired_cfg_error
        from station_knots
        where deleted_at is null
        order by created_at asc
        "#,
    )
    .fetch_all(executor)
    .await?;

    Ok(knots)
}

pub async fn station_knot_by_hardware_uid(
    executor: impl PgExecutor<'_>,
    hardware_uid: &str,
) -> Result<Knot, KnotStoreError> {
    let knot = sqlx::query_as(
        r#"
        select
            id,
            station_hub_id as hub_id,
            name,
            hardware_uid,
            role,
            status,
            desired_cfg_version,
            cfg_version,
            desired_cfg_status,
            desired_cfg_error
        from station_knots
        where hardware_uid = $1
            and deleted_at is null
        "#,
    )
    .bind(hardware_uid)
    .fetch_one(executor)
    .await?;

    Ok(knot)
}

pub async fn increment_station_knot_config_version(
    executor: impl PgExecutor<'_>,
    knot_id: KnotId,
) -> Result<i64, KnotStoreError> {
    let version = sqlx::query_scalar(
        r#"
        update station_knots
        set
            desired_cfg_version = desired_cfg_version + 1,
            desired_cfg_status = 'pending',
            desired_cfg_error = null
        where id = $1
            and deleted_at is null
        returning desired_cfg_version
        "#,
    )
    .bind(knot_id.uuid_v4())
    .fetch_optional(executor)
    .await?;

    version.ok_or(KnotStoreError::NotFound)
}

pub async fn find_or_insert_station_knot_by_hardware_uid(
    txn: &mut PgTransaction<'_>,
    knot: &NewKnot,
) -> Result<Knot, KnotStoreError> {
    match station_knot_by_hardware_uid(&mut **txn, &knot.hardware_uid).await {
        Ok(knot) => Ok(knot),
        Err(KnotStoreError::NotFound) => insert_station_knot(&mut **txn, knot).await,
        Err(err) => Err(err),
    }
}
