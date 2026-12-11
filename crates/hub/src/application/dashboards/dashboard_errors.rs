// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::domain::DashboardValidationError;
use crate::infrastructure::store::{DashboardStoreError, SensorStoreError};
use derive_more::{Display, From};

#[derive(Debug, Display, From)]
pub enum HubDashboardError {
    #[display("dashboard validation error: {_0}")]
    DashboardValidation(DashboardValidationError),
    #[display("dashboard store error: {_0}")]
    DashboardStore(DashboardStoreError),
    #[display("sensor store error: {_0}")]
    SensorStore(SensorStoreError),
    #[display(
        "dashboard component refresh interval {refresh_interval_ms}ms is lower than sensor measurement interval {measurement_interval_ms}ms"
    )]
    InvalidRefreshInterval {
        refresh_interval_ms: i32,
        measurement_interval_ms: i32,
    },
}

impl std::error::Error for HubDashboardError {}
