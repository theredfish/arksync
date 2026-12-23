// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Wasm display adapter. The browser only copies the resulting RGBA pixels.
use arksync_knot::plant::PlantKnot;
use arksync_pixel_art::{DrawTarget, OriginDimensions, Pixel, Rgb565, Rgb888, RgbColor, Size};
use arksync_plant::{demo_input, plant_knot, simulated_adc, PlantDisplay};
use arksync_sensor::dfrobot::Sen0308Emulator;
use std::{cell::RefCell, convert::Infallible};

struct Lcd(Vec<u8>);

impl OriginDimensions for Lcd {
    fn size(&self) -> Size {
        Size::new(240, 240)
    }
}

impl DrawTarget for Lcd {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Infallible> {
        for Pixel(p, color) in pixels {
            let start = (p.y * 240 + p.x) as usize * 4;
            let c = Rgb888::from(color);
            self.0[start..start + 4].copy_from_slice(&[c.r(), c.g(), c.b(), 255]);
        }
        Ok(())
    }
}

struct Preview {
    knot: PlantKnot,
    input: Sen0308Emulator,
    screen: PlantDisplay,
    lcd: Lcd,
    tenths: u16,
}

thread_local! {
    static PREVIEW: RefCell<Preview> = RefCell::new(Preview {
        knot: plant_knot(),
        input: demo_input(),
        screen: PlantDisplay::default(),
        lcd: Lcd(vec![0; 240 * 240 * 4]),
        tenths: 0,
    });
}

/// Negative requests advance the demo. Other values select tenths of a percent.
/// The buffer remains owned by the instance and is valid until the next render.
#[no_mangle]
pub extern "C" fn render(tenths: i32) -> *const u8 {
    PREVIEW.with_borrow_mut(|preview| {
        let reading = if tenths < 0 {
            preview.knot.sample(&mut preview.input)
        } else {
            let raw = simulated_adc(tenths.min(1000) as u16);
            preview.knot.sample(&mut || Ok(raw))
        }
        .unwrap();
        preview.tenths = reading.soil.moisture.tenths();
        preview.screen.show(&mut preview.lcd, reading).unwrap();
        preview.lcd.0.as_ptr()
    })
}

#[no_mangle]
pub extern "C" fn moisture() -> u16 {
    PREVIEW.with_borrow(|preview| preview.tenths)
}
