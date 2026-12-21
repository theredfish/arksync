// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Runtime-independent wire contracts shared by ArkSync actors.
//!
//! Device data with the same representation in the runtime and on the wire
//! comes from `arksync-device-model`. Adapters translate differing models.
//! Changes to shared fields and variants must preserve the Postcard contract.

#![no_std]

extern crate alloc;

mod actor;
mod config;
mod envelope;
mod frame;
pub mod knot;

pub use actor::*;
pub use config::*;
pub use envelope::*;
pub use frame::*;
