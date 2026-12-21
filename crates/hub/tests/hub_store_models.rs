// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use arksync_event_router::EventId;
use arksync_hub::{
    create_dashboard, create_dashboard_component, dashboard_by_id, dashboard_by_name,
    insert_sensor, list_dashboard_components, list_dashboards, list_knots, list_sensors,
    load_latest_sensor_measurement, load_sensor_time_series, record_sensor_measurement,
    sensor_by_id, setup_local_station, DashboardComponent, DashboardComponentKind, PluggedSensor,
    SensorDriver, SensorKind, SensorMeasurement, SensorProtocol,
};
use arksync_knot::domain::KnotEventSource;
use arksync_sensor::core::MeasurementUnit;
use arksync_sensor::infrastructure::events::SensorConnectionMetadata;
use arksync_utils::time::now_utc_micros;
use chrono::Duration;
use serde_json::json;

#[arksync_testing::test]
async fn dashboard_components_round_trip_with_and_without_a_sensor(
    pool: arksync_testing::PgPool,
) -> eyre::Result<()> {
    let mut txn = pool.begin().await?;
    setup_local_station(&mut txn).await?;
    let knot = list_knots(&mut *txn).await?.pop().unwrap();
    let sensor = insert_sensor(
        &mut *txn,
        PluggedSensor {
            knot_id: knot.id,
            device_uid: "rkfTHk12L9ZCY39z".parse().unwrap(),
            kind: SensorKind::Ph,
            connection: SensorConnectionMetadata::I2c { address: 99 },
            firmware: None,
            measurement_interval_ms: 1200,
        },
    )
    .await?;
    assert_eq!(sensor.kind, SensorKind::Ph);
    assert_eq!(sensor.protocol, SensorProtocol::I2c);
    assert_eq!(sensor.driver, SensorDriver::AtlasScientificEzo);
    assert_eq!(sensor_by_id(&mut *txn, sensor.id).await?, sensor);

    let dashboard = create_dashboard(&mut *txn, "Water").await?;
    assert_eq!(dashboard_by_id(&mut *txn, dashboard.id).await?, dashboard);
    assert_eq!(dashboard_by_name(&mut *txn, "Water").await?, dashboard);
    assert_eq!(
        list_dashboards(&mut *txn).await?,
        std::slice::from_ref(&dashboard)
    );
    for (kind, sensor_id) in [
        (DashboardComponentKind::Gauge, None),
        (DashboardComponentKind::LineChart, Some(sensor.id)),
    ] {
        let component = DashboardComponent::new(
            dashboard.id,
            sensor_id,
            kind,
            "pH".into(),
            1500,
            json!({"min": 0, "max": 14}),
        )?;
        let inserted = create_dashboard_component(&mut txn, component.clone()).await?;
        assert_eq!(inserted, component);
        let components = list_dashboard_components(&mut *txn, dashboard.id).await?;
        assert!(components.contains(&component));
    }
    Ok(())
}

#[arksync_testing::test]
async fn database_sensor_kinds_and_measurement_points_keep_their_values(
    pool: arksync_testing::PgPool,
) -> eyre::Result<()> {
    let mut txn = pool.begin().await?;
    setup_local_station(&mut txn).await?;
    let knot = list_knots(&mut *txn).await?.pop().unwrap();
    sqlx::query(
        "insert into sensors (knot_id, device_uid, kind, driver, protocol)
         select $1, kind::text, kind, 'atlas_scientific_ezo', 'uart'
         from unnest(enum_range(null::sensor_kind)) as kind",
    )
    .bind(knot.id.uuid_v4())
    .execute(&mut *txn)
    .await?;
    let sensors = list_sensors(&mut *txn).await?;
    for sensor in &sensors {
        assert_eq!(serde_json::to_value(sensor.kind)?, sensor.device_uid);
        assert_eq!(sensor.protocol, SensorProtocol::Uart);
    }
    let sensor = sensors
        .iter()
        .find(|s| s.kind == SensorKind::Humidity)
        .unwrap();
    let start = now_utc_micros();
    for offset in 0..3 {
        let measurement = SensorMeasurement {
            source: KnotEventSource::Knot {
                hub_id: knot.hub_id,
                knot_id: knot.id,
            },
            sensor_id: sensor.id,
            kind: sensor.kind,
            value: 60.0 + offset as f64,
            unit: MeasurementUnit::Raw,
            measured_at: start + Duration::seconds(offset),
            received_at: start + Duration::seconds(3),
        };
        record_sensor_measurement(&mut *txn, EventId::new(), &measurement).await?;
        assert_eq!(
            load_latest_sensor_measurement(&mut *txn).await?,
            Some(measurement)
        );
    }
    let series =
        load_sensor_time_series(&mut *txn, sensor.id, start, start + Duration::seconds(2), 2)
            .await?;
    assert_eq!(series.points.len(), 2);
    assert_eq!(series.points[0].value, 61.0);
    assert_eq!(series.points[1].value, 62.0);
    assert_eq!(series.points[1].measured_at, start + Duration::seconds(2));
    assert_eq!(series.points[1].unit, MeasurementUnit::Raw);
    Ok(())
}
