// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// A simulated source advanced once per sample, independently of the clock.
pub trait SensorEmulator {
    type Sample;

    fn next_sample(&mut self) -> Self::Sample;
}
