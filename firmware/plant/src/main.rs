// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#![cfg_attr(target_arch = "xtensa", no_std, no_main)]

#[cfg(target_arch = "xtensa")]
mod esp32s3;

// Host tools can select every feature when checking the workspace.
#[cfg(not(target_arch = "xtensa"))]
fn main() -> Result<(), &'static str> {
    Err("Build for xtensa-esp32s3-none-elf or run firmware/plant/preview.sh for a browser preview")
}
