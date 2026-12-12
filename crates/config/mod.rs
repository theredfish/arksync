// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Each crate defines its settings for the environment shared by the process.

#![cfg_attr(not(feature = "std"), no_std)]

mod config_handler;
#[cfg(feature = "std")]
mod host;

pub use config_handler::ConfigHandler;
#[cfg(feature = "std")]
pub use host::InvalidEnvironment;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Environment {
    #[default]
    Development,
}
