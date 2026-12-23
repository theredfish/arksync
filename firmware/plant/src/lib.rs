// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#![no_std]

mod garden;
mod status;

use arksync_knot::plant::{PlantKnot, PlantReading};
use arksync_pixel_art::{rgb, Canvas, DrawTarget, Rgb565};
use arksync_sensor::dfrobot::{Sen0308, Sen0308Emulator};

// Provisional 12-bit counts. Replace with readings from your probe and soil.
pub const DRY: u16 = 3300;
pub const WET: u16 = 300;
pub const ALERT: u8 = 30;
pub const RECOVERY: u8 = 35;

pub fn plant_knot() -> PlantKnot {
    const {
        assert!(DRY <= 4095, "12-bit ADC counts expected");
        let sensor = Sen0308::new(DRY, WET).expect("dry ADC count must exceed wet");
        PlantKnot::new(sensor, ALERT, RECOVERY).expect("invalid moisture thresholds")
    }
}

/// Map a preview setting back to the same input domain as the board.
pub fn simulated_adc(tenths: u16) -> u16 {
    let delta = u32::from(DRY - WET) * u32::from(tenths.min(1000));
    DRY - ((delta + 500) / 1000) as u16
}

pub fn demo_input() -> Sen0308Emulator {
    // Include both transitions even after tuning the thresholds.
    let min = simulated_adc(u16::from(RECOVERY + 15) * 10);
    let max = simulated_adc(u16::from(ALERT.saturating_sub(15)) * 10);
    Sen0308Emulator::new(42, min, max).expect("calibration span too narrow for the demo")
}

const SKY: Rgb565 = rgb(0x161b38);
type Frame = Canvas<80, 80>;

pub struct PlantDisplay {
    frame: Frame,
    last: Option<PlantReading>,
}

impl Default for PlantDisplay {
    fn default() -> Self {
        Self {
            frame: Frame::new(SKY),
            last: None,
        }
    }
}

impl PlantDisplay {
    /// Hide the value after a failed conversion. The next sample repaints the scene.
    pub fn unavailable<D: DrawTarget<Color = Rgb565>>(
        &mut self,
        display: &mut D,
    ) -> Result<(), D::Error> {
        self.last = None;
        self.frame.rect(0, 0, 80, status::TOP, SKY);
        status::draw(&mut self.frame, None);
        self.frame.present_from(display, 0, SKY)
    }

    pub fn show<D: DrawTarget<Color = Rgb565>>(
        &mut self,
        display: &mut D,
        reading: PlantReading,
    ) -> Result<(), D::Error> {
        let redraw = self.last.is_none_or(|last| last.state != reading.state);
        if redraw {
            garden::draw(&mut self.frame, reading.state);
        } else if self
            .last
            .is_some_and(|last| last.soil.moisture == reading.soil.moisture)
        {
            return Ok(());
        }
        status::draw(&mut self.frame, Some(reading.soil.moisture.tenths()));
        self.last = None; // Retry the full frame if the transfer fails.
        self.frame
            .present_from(display, if redraw { 0 } else { status::TOP }, SKY)?;
        self.last = Some(reading);
        Ok(())
    }
}
