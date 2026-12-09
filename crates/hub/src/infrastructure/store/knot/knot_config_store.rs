// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use arksync_event_router::EventId;
use arksync_protocol::knot::KnotConfig;
use arksync_utils::uuid::Uuid;
use sqlx::{PgExecutor, PgTransaction};

use super::KnotConfigStatus;

/// Register the exact configuration before sending it. Reusing an ID with
/// different content or issuing a version other than the desired one fails.
pub async fn insert_knot_config_delivery(
    executor: impl PgExecutor<'_>,
    event_id: EventId,
    config: &KnotConfig,
) -> Result<bool, sqlx::Error> {
    let Ok(version) = i64::try_from(config.version) else {
        return Ok(false);
    };
    let result = sqlx::query(
        r#"
        insert into knot_config_deliveries (event_id, station_knot_id, config)
        select $1, id, $4 from station_knots
        where id = $2 and next_cfg_version = $3 and deleted_at is null
        on conflict (event_id) do update set event_id = excluded.event_id
        where knot_config_deliveries.station_knot_id = excluded.station_knot_id
          and knot_config_deliveries.config = excluded.config
        "#,
    )
    .bind(event_id.uuid_v4())
    .bind(Uuid::from_bytes(config.knot_id))
    .bind(version)
    .bind(sqlx::types::Json(config))
    .execute(executor)
    .await?;
    Ok(result.rows_affected() == 1)
}

#[derive(sqlx::FromRow)]
struct ConfigDelivery {
    station_knot_id: Uuid,
    config_version: i64,
    status: KnotConfigStatus,
    error: Option<String>,
}

/// Correlate and settle one delivery, preserving monotonic applied versions.
/// A stale but legitimate confirmation is accepted without replacing newer state.
pub async fn settle_knot_config_delivery(
    txn: &mut PgTransaction<'_>,
    event_id: EventId,
    hardware_uid: &str,
    version: u64,
    rejection: Option<&str>,
) -> Result<bool, sqlx::Error> {
    let delivery: Option<ConfigDelivery> = sqlx::query_as(
        r#"
        select d.station_knot_id, (d.config ->> 'version')::bigint as config_version, d.status, d.error
        from knot_config_deliveries d
        join station_knots k on k.id = d.station_knot_id
        where d.event_id = $1 and k.hardware_uid = $2 and k.deleted_at is null
        for update of d
        "#,
    )
    .bind(event_id.uuid_v4())
    .bind(hardware_uid)
    .fetch_optional(&mut **txn)
    .await?;
    let Some(delivery) = delivery else {
        return Ok(false);
    };
    if u64::try_from(delivery.config_version).ok() != Some(version) {
        return Ok(false);
    }
    let status = if rejection.is_some() {
        KnotConfigStatus::Rejected
    } else {
        KnotConfigStatus::Applied
    };
    if delivery.status != KnotConfigStatus::Pending {
        return Ok(delivery.status == status && delivery.error.as_deref() == rejection);
    }
    sqlx::query("update knot_config_deliveries set status = $2, error = $3 where event_id = $1")
        .bind(event_id.uuid_v4())
        .bind(status)
        .bind(rejection)
        .execute(&mut **txn)
        .await?;
    sqlx::query(
        r#"
        update station_knots
        set cfg_version = case when $3 = 'applied'
                then greatest(cfg_version, $2) else cfg_version end,
            next_cfg_status = case when next_cfg_version = $2
                and (cfg_version is null or cfg_version < $2 or $3 = 'applied')
                then $3 else next_cfg_status end,
            next_cfg_error = case when next_cfg_version = $2
                and (cfg_version is null or cfg_version < $2 or $3 = 'applied')
                then $4 else next_cfg_error end
        where id = $1 and next_cfg_version >= $2 and deleted_at is null
        "#,
    )
    .bind(delivery.station_knot_id)
    .bind(delivery.config_version)
    .bind(status)
    .bind(rejection)
    .execute(&mut **txn)
    .await?;
    Ok(true)
}

/// Look up an issued command without trusting a version supplied by the peer.
pub async fn knot_config_delivery_version(
    executor: impl PgExecutor<'_>,
    event_id: EventId,
    hardware_uid: &str,
) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar(
        r#"
        select (d.config ->> 'version')::bigint
        from knot_config_deliveries d
        join station_knots k on k.id = d.station_knot_id
        where d.event_id = $1 and k.hardware_uid = $2 and k.deleted_at is null
        "#,
    )
    .bind(event_id.uuid_v4())
    .bind(hardware_uid)
    .fetch_optional(executor)
    .await
}
