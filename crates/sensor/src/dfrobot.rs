// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Gravity SEN0308 capacitive soil probe. Its voltage falls as moisture rises.

use crate::analog::AnalogInput;
use crate::emulation::SensorEmulator;
use core::convert::Infallible;
use rand::{rngs::SmallRng, Rng, SeedableRng};

/// Relative moisture in tenths of a percent, from 0 to 1000 inclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SoilMoisture(u16);

impl SoilMoisture {
    pub const fn tenths(self) -> u16 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SoilReading {
    pub raw: u16,
    pub moisture: SoilMoisture,
}

/// Two-point calibration in ADC counts, measured with the same ADC configuration.
#[derive(Clone, Copy, Debug)]
pub struct Sen0308 {
    dry: u16,
    wet: u16,
}

impl Sen0308 {
    pub const fn new(dry: u16, wet: u16) -> Option<Self> {
        if dry > wet {
            Some(Self { dry, wet })
        } else {
            None
        }
    }

    pub fn read<A: AnalogInput>(&self, input: &mut A) -> Result<SoilReading, A::Error> {
        let raw = input.read_raw()?;
        let span = u32::from(self.dry - self.wet);
        let delta = u32::from(self.dry - raw.clamp(self.wet, self.dry));
        let moisture = SoilMoisture(((delta * 1000 + span / 2) / span) as u16);
        Ok(SoilReading { raw, moisture })
    }
}

/// A seeded sweep with random step sizes. Turning at the limits guarantees
/// that a demo repeatedly crosses any threshold inside the range.
pub struct Sen0308Emulator {
    rng: SmallRng,
    min: u16,
    max: u16,
    raw: u16,
    rising: bool,
}

impl Sen0308Emulator {
    pub fn new(seed: u64, min: u16, max: u16) -> Option<Self> {
        (min < max).then(|| Self {
            rng: SmallRng::seed_from_u64(seed),
            min,
            max,
            raw: min,
            rising: true,
        })
    }
}

impl SensorEmulator for Sen0308Emulator {
    type Sample = u16;

    fn next_sample(&mut self) -> u16 {
        let span = self.max - self.min;
        let step = self
            .rng
            .random_range((span / 40).max(1)..=(span / 12).max(1));
        if self.rising {
            self.raw = self.raw.saturating_add(step).min(self.max);
            self.rising = self.raw < self.max;
        } else {
            self.raw = self.raw.saturating_sub(step).max(self.min);
            self.rising = self.raw == self.min;
        }
        self.raw
    }
}

impl AnalogInput for Sen0308Emulator {
    type Error = Infallible;

    fn read_raw(&mut self) -> Result<u16, Self::Error> {
        Ok(self.next_sample())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inverse_calibration_clamps_and_rounds_without_losing_raw_counts() {
        assert!(Sen0308::new(0, 0).is_none());
        assert!(Sen0308::new(500, 3000).is_none());
        let sensor = Sen0308::new(3500, 500).unwrap();
        for (raw, expected) in [
            (0, 1000),
            (500, 1000),
            (2001, 500),
            (3035, 155),
            (3500, 0),
            (4095, 0),
        ] {
            let reading = sensor.read(&mut || Ok::<_, Infallible>(raw)).unwrap();
            assert_eq!(reading.raw, raw);
            assert_eq!(reading.moisture.tenths(), expected);
        }
        assert_eq!(sensor.read(&mut || Err("adc")), Err("adc"));
    }

    #[test]
    fn emulator_is_bounded_smooth_and_reproducible() {
        assert!(Sen0308Emulator::new(0, 1, 1).is_none());
        let mut input = Sen0308Emulator::new(42, 1000, 1600).unwrap();
        let mut replay = Sen0308Emulator::new(42, 1000, 1600).unwrap();
        let mut previous = 1000;
        let mut turns = 0;
        for _ in 0..200 {
            let raw = input.read_raw().unwrap();
            assert_eq!(raw, replay.next_sample());
            assert!((1000..=1600).contains(&raw));
            assert!((1..=50).contains(&raw.abs_diff(previous)));
            if raw == 1000 || raw == 1600 {
                turns += 1;
            }
            previous = raw;
        }
        assert!(turns >= 4);
    }
}
