// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// An ADC channel, in raw counts. The board owns the pin, attenuation and resolution.
pub trait AnalogInput {
    type Error;

    fn read_raw(&mut self) -> Result<u16, Self::Error>;
}

impl<E, F: FnMut() -> Result<u16, E>> AnalogInput for F {
    type Error = E;

    fn read_raw(&mut self) -> Result<u16, E> {
        self()
    }
}
