// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Shared event routing infrastructure between ArkSync bounded contexts.
//!
//! Bounded contexts own their event payload definitions. This crate owns the
//! generic envelope, subscription, handler, and codec mechanics used to move
//! those events.

#![no_std]

extern crate alloc;

mod event;
mod ids;
pub mod postcard;
mod router;

pub use event::*;
pub use ids::*;
pub use postcard::*;
pub use router::*;

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::{String, ToString};
    use chrono::{DateTime, Utc};
    use serde::{Deserialize, Serialize};

    fn timestamp(unix_millis: i64) -> DateTime<Utc> {
        DateTime::from_timestamp_millis(unix_millis).unwrap()
    }

    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum TestEvent {
        Observed { label: String },
        Ignored,
    }

    #[test]
    fn postcard_round_trips_event_envelope_at_microsecond_precision() {
        let event = EventEnvelope::new_with_id(
            EventId::from_bytes([1; 16]),
            "knot:test".to_string(),
            DateTime::from_timestamp(1_779_840_000, 123_456_789).unwrap(),
            TestEvent::Observed {
                label: "rtd".to_string(),
            },
        );
        let mut buffer = [0; 128];

        let encoded = event.encode_postcard(&mut buffer).unwrap();
        let decoded: EventEnvelope<TestEvent, String> =
            EventEnvelope::decode_postcard(encoded).unwrap();

        assert_eq!(event.occurred_at.timestamp_subsec_nanos(), 123_456_000);
        assert_eq!(decoded, event);
    }

    #[test]
    fn event_router_delivers_matching_events() {
        let mut router = EventRouter::new();
        router.subscribe_where(
            |event| matches!(event.payload, TestEvent::Observed { .. }),
            |_event: &EventEnvelope<TestEvent>| Ok(()),
        );
        let event = EventEnvelope::new_with_id(
            EventId::from_bytes([1; 16]),
            (),
            timestamp(1_779_840_000_000),
            TestEvent::Observed {
                label: "rtd".to_string(),
            },
        );

        let report = router.publish(&event);

        assert_eq!(report.matched, 1);
        assert_eq!(report.delivered, 1);
        assert_eq!(report.rejected, 0);
    }

    #[test]
    fn event_router_skips_filtered_events() {
        let mut router = EventRouter::new();
        router.subscribe_where(
            |event| matches!(event.payload, TestEvent::Observed { .. }),
            |_event: &EventEnvelope<TestEvent>| Ok(()),
        );
        let event = EventEnvelope::new_with_id(
            EventId::from_bytes([1; 16]),
            (),
            timestamp(1_779_840_000_000),
            TestEvent::Ignored,
        );

        let report = router.publish(&event);

        assert_eq!(report.matched, 0);
        assert_eq!(report.delivered, 0);
        assert_eq!(report.rejected, 0);
    }

    #[test]
    fn event_router_delivers_all_events_with_unit_filter() {
        let mut router = EventRouter::new();
        router.subscribe(|_event: &EventEnvelope<TestEvent>| Ok(()));
        let event = EventEnvelope::new_with_id(
            EventId::from_bytes([1; 16]),
            (),
            timestamp(1_779_840_000_000),
            TestEvent::Ignored,
        );

        let report = router.publish(&event);

        assert_eq!(report.delivered, 1);
    }

    #[test]
    fn event_router_continues_after_a_handler_rejects_an_event() {
        let mut router = EventRouter::new();
        router.subscribe(|_event: &EventEnvelope<TestEvent>| Err(EventHandlerError::Rejected));
        router.subscribe(|_event: &EventEnvelope<TestEvent>| Ok(()));
        let event = EventEnvelope::new_with_id(
            EventId::from_bytes([1; 16]),
            (),
            timestamp(1_779_840_000_000),
            TestEvent::Ignored,
        );

        let report = router.publish(&event);

        assert_eq!(report.matched, 2);
        assert_eq!(report.delivered, 1);
        assert_eq!(report.rejected, 1);
    }

    #[test]
    fn postcard_reports_buffer_too_small() {
        let event = EventEnvelope::new_with_id(
            EventId::from_bytes([1; 16]),
            (),
            timestamp(1_779_840_000_000),
            TestEvent::Observed {
                label: "rtd".to_string(),
            },
        );
        let mut buffer = [0; 1];

        let result = event.encode_postcard(&mut buffer);

        assert!(matches!(result, Err(postcard::Error::SerializeBufferFull)));
    }

    #[cfg(feature = "uuid-v4")]
    #[test]
    fn event_envelope_new_generates_event_id() {
        let event = EventEnvelope::new((), timestamp(1_779_840_000_000), TestEvent::Ignored);
        let event_id = event.id.uuid_v4();

        assert_eq!(event_id.get_version_num(), 4);
    }
}
