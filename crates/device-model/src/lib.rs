// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Device data shared by hardware services and the Hub/Knot protocol.
//! Field order and enum discriminants are part of the Postcard wire format.

#![no_std]

extern crate alloc;

pub mod actuator;
pub mod sensor;
