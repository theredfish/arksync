// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

pub mod analog;
pub mod core;
pub mod device_uid;
pub mod dfrobot;
pub mod emulation;
pub mod i2c_bus;

#[cfg(feature = "std")]
pub mod error;
#[cfg(feature = "std")]
pub mod ezo;
#[cfg(feature = "std")]
pub mod infrastructure;
#[cfg(feature = "std")]
pub mod sensor;
#[cfg(feature = "std")]
pub mod serial_port;
#[cfg(feature = "std")]
pub mod services;
