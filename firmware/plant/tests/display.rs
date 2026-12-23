// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use arksync_knot::plant::{PlantKnot, PlantState};
use arksync_pixel_art::{rgb, DrawTarget, OriginDimensions, Pixel, Rgb565, Size};
use arksync_plant::{demo_input, plant_knot, PlantDisplay};
use arksync_sensor::dfrobot::Sen0308;
use std::convert::Infallible;

struct Lcd {
    pixels: Vec<Rgb565>,
    writes: usize,
    fail: bool,
}

impl Lcd {
    fn new() -> Self {
        Self {
            pixels: vec![rgb(0); 240 * 240],
            writes: 0,
            fail: false,
        }
    }
}

impl OriginDimensions for Lcd {
    fn size(&self) -> Size {
        Size::new(240, 240)
    }
}

impl DrawTarget for Lcd {
    type Color = Rgb565;
    type Error = ();

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(&mut self, pixels: I) -> Result<(), ()> {
        if self.fail {
            return Err(());
        }
        for Pixel(p, color) in pixels {
            assert!((0..240).contains(&p.x) && (0..240).contains(&p.y));
            self.pixels[(p.y * 240 + p.x) as usize] = color;
            self.writes += 1;
        }
        Ok(())
    }
}

#[test]
fn incremental_transfers_match_a_fresh_frame_and_retry_after_failure() {
    let mut lcd = Lcd::new();
    let mut screen = PlantDisplay::default();
    let mut knot = PlantKnot::new(Sen0308::new(1000, 0).unwrap(), 30, 35).unwrap();
    let full = 240 * 240;
    let footer = 240 * 48;
    for (tenths, writes) in [
        (1000, full),
        (658, footer),
        (658, 0),
        (155, full),
        (200, footer),
        (0, footer),
        (9, footer),
        (358, full),
    ] {
        let raw = 1000 - tenths;
        let reading = knot.sample(&mut || Ok::<_, Infallible>(raw)).unwrap();
        lcd.writes = 0;
        screen.show(&mut lcd, reading).unwrap();
        assert_eq!(lcd.writes, writes);
        let mut reference = Lcd::new();
        PlantDisplay::default()
            .show(&mut reference, reading)
            .unwrap();
        assert_eq!(lcd.pixels, reference.pixels);
    }

    let reading = knot.sample(&mut || Ok::<_, Infallible>(0)).unwrap();
    lcd.fail = true;
    assert_eq!(screen.show(&mut lcd, reading), Err(()));
    lcd.fail = false;
    lcd.writes = 0;
    screen.show(&mut lcd, reading).unwrap();
    assert_eq!(lcd.writes, full);

    let valid = lcd.pixels.clone();
    screen.unavailable(&mut lcd).unwrap();
    assert_ne!(lcd.pixels[240 * 192..], valid[240 * 192..]);
    screen.show(&mut lcd, reading).unwrap();
    assert_eq!(lcd.pixels, valid);
}

#[test]
fn demo_repeatedly_changes_the_plant_sprite() {
    let mut input = demo_input();
    let mut knot = plant_knot();
    let mut lcd = Lcd::new();
    let mut screen = PlantDisplay::default();
    let mut last = PlantState::Watered;
    let mut transitions = 0;
    for _ in 0..100 {
        let reading = knot.sample(&mut input).unwrap();
        let before = lcd.pixels[..240 * 192].to_vec();
        screen.show(&mut lcd, reading).unwrap();
        if last != reading.state {
            assert_ne!(before, lcd.pixels[..240 * 192]);
            transitions += 1;
            last = reading.state;
        }
    }
    assert!(transitions >= 3);
}
