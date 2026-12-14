// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use chrono::{DateTime, SubsecRound, Utc};

/// Keep the microsecond precision shared by protocol frames and PostgreSQL.
pub fn truncate_to_micros(timestamp: DateTime<Utc>) -> DateTime<Utc> {
    timestamp.trunc_subsecs(6)
}

/// Read the host wall clock at ArkSync's timestamp precision.
#[cfg(feature = "std")]
pub fn now_utc_micros() -> DateTime<Utc> {
    truncate_to_micros(Utc::now())
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;

    #[test]
    fn host_time_round_trips_through_unix_microseconds() {
        let now = now_utc_micros();
        assert_eq!(
            DateTime::from_timestamp_micros(now.timestamp_micros()),
            Some(now)
        );
    }
}
