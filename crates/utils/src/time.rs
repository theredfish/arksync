// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use serde::{Deserialize, Serialize};
#[cfg(feature = "std")]
use std::time::{SystemTime, UNIX_EPOCH};

/// An instant in UTC, expressed as milliseconds since the Unix epoch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Timestamp {
    pub unix_millis: i64,
}

impl Timestamp {
    pub const fn from_unix_millis(unix_millis: i64) -> Self {
        Self { unix_millis }
    }

    /// Read the host wall clock. Embedded runtimes supply their own Unix time.
    #[cfg(feature = "std")]
    pub fn now() -> Self {
        Self::from_system_time(SystemTime::now())
    }

    #[cfg(feature = "std")]
    fn from_system_time(time: SystemTime) -> Self {
        let unix_nanos = match time.duration_since(UNIX_EPOCH) {
            Ok(duration) => duration.as_nanos() as i128,
            Err(error) => -(error.duration().as_nanos() as i128),
        };
        let unix_millis = unix_nanos
            .div_euclid(1_000_000)
            .clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64;
        Self::from_unix_millis(unix_millis)
    }
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn system_time_rounds_down_to_unix_milliseconds() {
        let offset = Duration::from_micros(1_500);

        assert_eq!(
            Timestamp::from_system_time(UNIX_EPOCH + offset),
            Timestamp::from_unix_millis(1)
        );
        assert_eq!(
            Timestamp::from_system_time(UNIX_EPOCH - offset),
            Timestamp::from_unix_millis(-2)
        );
    }
}
