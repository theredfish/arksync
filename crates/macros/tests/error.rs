// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#![no_std]

extern crate alloc;

use alloc::format;

#[arksync_macros::error]
enum TestError<T> {
    Value(T),
}

#[test]
fn error_uses_debug_format_and_converts_from_its_payload() {
    let error = TestError::from(42_u8);
    let error: &dyn core::error::Error = &error;

    assert_eq!(format!("{error}"), "Value(42)");
    assert_eq!(format!("{error}"), format!("{error:?}"));
}

#[arksync_macros::error("Invalid setting")]
struct InvalidSetting;

#[test]
fn fixed_message_only_changes_display() {
    assert_eq!(format!("{InvalidSetting}"), "Invalid setting");
    assert_eq!(format!("{InvalidSetting:?}"), "InvalidSetting");
}
