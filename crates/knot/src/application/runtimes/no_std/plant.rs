// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Autonomous plant Knot. The board supplies an ADC and the sampling clock.

use arksync_sensor::analog::AnalogInput;
use arksync_sensor::dfrobot::{Sen0308, SoilReading};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlantState {
    Watered,
    Thirsty,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlantReading {
    pub soil: SoilReading,
    pub state: PlantState,
}

pub struct PlantKnot {
    sensor: Sen0308,
    alert: u16,
    recovery: u16,
    state: PlantState,
}

impl PlantKnot {
    /// Enter the dry state below `alert`, recover at or above `recovery`.
    /// Both limits are in whole percent. A first reading in the gap is watered.
    pub const fn new(sensor: Sen0308, alert: u8, recovery: u8) -> Option<Self> {
        if alert == 0 || alert >= recovery || recovery > 100 {
            return None;
        }
        Some(Self {
            sensor,
            alert: alert as u16 * 10,
            recovery: recovery as u16 * 10,
            state: PlantState::Watered,
        })
    }

    pub fn sample<A: AnalogInput>(&mut self, input: &mut A) -> Result<PlantReading, A::Error> {
        let soil = self.sensor.read(input)?;
        if soil.moisture.tenths() < self.alert {
            self.state = PlantState::Thirsty;
        } else if soil.moisture.tenths() >= self.recovery {
            self.state = PlantState::Watered;
        }
        Ok(PlantReading {
            soil,
            state: self.state,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use PlantState::*;

    #[test]
    fn hysteresis_survives_noise_and_failed_conversions() {
        let probe = Sen0308::new(1000, 0).unwrap();
        assert!(PlantKnot::new(probe, 30, 30).is_none());
        assert!(PlantKnot::new(probe, 30, 101).is_none());
        let mut knot = PlantKnot::new(probe, 30, 35).unwrap();
        for (raw, expected) in [
            (700, Watered),
            (701, Thirsty),
            (700, Thirsty),
            (651, Thirsty),
            (650, Watered),
            (685, Watered),
        ] {
            let reading = knot.sample(&mut || Ok::<_, ()>(raw)).unwrap();
            assert_eq!(reading.state, expected);
            assert_eq!(knot.sample(&mut || Err("failure")), Err("failure"));
        }
    }
}
