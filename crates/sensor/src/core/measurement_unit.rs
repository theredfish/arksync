// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, derive_more::FromStr, PartialEq, Eq, Serialize, Deserialize)]
#[from_str(rename_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum MeasurementUnit {
    Celsius,
    Raw,
}

impl MeasurementUnit {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Celsius => "celsius",
            Self::Raw => "raw",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::MeasurementUnit;

    #[test]
    fn measurement_units_round_trip_through_their_storage_names() {
        for (unit, name) in [
            (MeasurementUnit::Celsius, "celsius"),
            (MeasurementUnit::Raw, "raw"),
        ] {
            assert_eq!(unit.as_str(), name);
            assert_eq!(name.parse::<MeasurementUnit>().unwrap(), unit);
        }
        assert!("unknown".parse::<MeasurementUnit>().is_err());
    }
}
