// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::domain::{Dashboard, DashboardComponent, DashboardId, SensorId};
use arksync_utils::uuid::Uuid;
use derive_more::Display;
use sqlx::PgExecutor;

// SQLx converts Uuid into SensorId directly, but cannot apply that conversion
// inside Option. Decode NULL here while keeping the shared ID free of SQLx.
#[derive(sqlx::Decode)]
#[sqlx(transparent)]
struct NullableSensorId(Option<Uuid>);

impl From<NullableSensorId> for Option<SensorId> {
    fn from(id: NullableSensorId) -> Self {
        id.0.map(SensorId::from)
    }
}

#[derive(Debug, Display)]
pub enum DashboardStoreError {
    #[display("dashboard not found")]
    NotFound,
    #[display("dashboard already exists")]
    AlreadyExists,
    #[display("dashboard database error: {_0}")]
    Database(sqlx::Error),
}

impl std::error::Error for DashboardStoreError {}

impl From<sqlx::Error> for DashboardStoreError {
    fn from(err: sqlx::Error) -> Self {
        if let sqlx::Error::Database(database_error) = &err {
            if database_error.is_unique_violation() {
                return DashboardStoreError::AlreadyExists;
            }
        }

        DashboardStoreError::Database(err)
    }
}

pub async fn list_dashboards(
    executor: impl PgExecutor<'_>,
) -> Result<Vec<Dashboard>, DashboardStoreError> {
    let dashboards = sqlx::query_as!(
        Dashboard,
        r#"
        select
            id,
            name
        from dashboards
        where deleted_at is null
        order by created_at asc
        "#,
    )
    .fetch_all(executor)
    .await?;

    Ok(dashboards)
}

pub async fn dashboard_by_id(
    executor: impl PgExecutor<'_>,
    dashboard_id: DashboardId,
) -> Result<Dashboard, DashboardStoreError> {
    let dashboard = sqlx::query_as!(
        Dashboard,
        r#"
        select
            id,
            name
        from dashboards
        where id = $1
            and deleted_at is null
        "#,
        dashboard_id.uuid_v4(),
    )
    .fetch_optional(executor)
    .await?;

    dashboard.ok_or(DashboardStoreError::NotFound)
}

pub async fn dashboard_by_name(
    executor: impl PgExecutor<'_>,
    name: &str,
) -> Result<Dashboard, DashboardStoreError> {
    let dashboard = sqlx::query_as!(
        Dashboard,
        r#"
        select
            id,
            name
        from dashboards
        where name = $1
            and deleted_at is null
        "#,
        name,
    )
    .fetch_optional(executor)
    .await?;

    dashboard.ok_or(DashboardStoreError::NotFound)
}

pub async fn insert_dashboard(
    executor: impl PgExecutor<'_>,
    dashboard: &Dashboard,
) -> Result<Dashboard, DashboardStoreError> {
    let inserted = sqlx::query_as!(
        Dashboard,
        r#"
        insert into dashboards (
            id,
            name
        )
        values (
            $1,
            $2
        )
        returning
            id,
            name
        "#,
        dashboard.id.uuid_v4(),
        &dashboard.name,
    )
    .fetch_one(executor)
    .await?;

    Ok(inserted)
}

pub async fn list_dashboard_components(
    executor: impl PgExecutor<'_>,
    dashboard_id: DashboardId,
) -> Result<Vec<DashboardComponent>, DashboardStoreError> {
    let components = sqlx::query_as!(
        DashboardComponent,
        r#"
        select
            id,
            dashboard_id,
            sensor_id as "sensor_id!: NullableSensorId",
            component_kind as "component_kind: _",
            title,
            refresh_interval_ms,
            config
        from dashboard_components
        where dashboard_id = $1
            and deleted_at is null
        order by created_at asc
        "#,
        dashboard_id.uuid_v4(),
    )
    .fetch_all(executor)
    .await?;

    Ok(components)
}

pub async fn insert_dashboard_component(
    executor: impl PgExecutor<'_>,
    component: &DashboardComponent,
) -> Result<DashboardComponent, DashboardStoreError> {
    let inserted = sqlx::query_as!(
        DashboardComponent,
        r#"
        insert into dashboard_components (
            id,
            dashboard_id,
            sensor_id,
            component_kind,
            title,
            refresh_interval_ms,
            config
        )
        values (
            $1,
            $2,
            $3,
            $4,
            $5,
            $6,
            $7
        )
        returning
            id,
            dashboard_id,
            sensor_id as "sensor_id!: NullableSensorId",
            component_kind as "component_kind: _",
            title,
            refresh_interval_ms,
            config
        "#,
        component.id.uuid_v4(),
        component.dashboard_id.uuid_v4(),
        component.sensor_id.map(|sensor_id| sensor_id.uuid_v4()),
        component.component_kind as _,
        &component.title,
        component.refresh_interval_ms,
        &component.config,
    )
    .fetch_one(executor)
    .await?;

    Ok(inserted)
}
