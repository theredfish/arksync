// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A small logical canvas streamed into an RGB565 display, without a heap.
#![no_std]

use embedded_graphics_core::primitives::Rectangle;
pub use embedded_graphics_core::{
    draw_target::DrawTarget,
    geometry::{OriginDimensions, Point, Size},
    pixelcolor::{Rgb565, Rgb888},
    Pixel,
};

/// Convert a 24-bit RGB palette entry to the display's native color format.
pub const fn rgb(hex: u32) -> Rgb565 {
    Rgb565::new(
        (hex >> 19) as u8,
        (hex >> 10) as u8 & 63,
        (hex >> 3) as u8 & 31,
    )
}

pub struct Canvas<const W: usize, const H: usize> {
    rows: [[Rgb565; W]; H],
}

impl<const W: usize, const H: usize> Canvas<W, H> {
    pub const fn new(background: Rgb565) -> Self {
        assert!(W > 0 && H > 0);
        Self {
            rows: [[background; W]; H],
        }
    }

    pub fn rect(&mut self, x: usize, y: usize, width: usize, height: usize, color: Rgb565) {
        for row in self.rows.iter_mut().skip(y).take(height) {
            row[x.min(W)..x.saturating_add(width).min(W)].fill(color);
        }
    }

    /// Stamp an ASCII sprite. The palette returns None for transparent pixels.
    pub fn sprite(
        &mut self,
        x: usize,
        y: usize,
        rows: &[&str],
        mirror: bool,
        palette: impl Fn(u8) -> Option<Rgb565>,
    ) {
        for (row, line) in self.rows.iter_mut().skip(y).zip(rows) {
            for (i, dst) in row.iter_mut().skip(x).take(line.len()).enumerate() {
                let col = if mirror { line.len() - 1 - i } else { i };
                if let Some(color) = palette(line.as_bytes()[col]) {
                    *dst = color;
                }
            }
        }
    }

    /// Scale to fit, preserving aspect ratio. Stream from a logical row to the
    /// bottom so a status update needs only one rectangular display transfer.
    pub fn present_from<D: DrawTarget<Color = Rgb565>>(
        &self,
        display: &mut D,
        first_row: usize,
        background: Rgb565,
    ) -> Result<(), D::Error> {
        let bounds = display.bounding_box();
        let Size { width, height } = bounds.size;
        if width == 0 || height == 0 || first_row >= H {
            return Ok(());
        }
        let (w, h) = (W as u32, H as u32);
        let view_w = width.min(height * w / h).max(1);
        let view_h = height.min(width * h / w).max(1);
        let left = (width - view_w) / 2;
        let top = (height - view_h) / 2;
        let start = if first_row == 0 {
            0
        } else {
            top + (first_row as u32 * view_h).div_ceil(h)
        };
        let area = Rectangle::new(
            bounds.top_left + Point::new(0, start as i32),
            Size::new(width, height - start),
        );
        let pixels = (start..height).flat_map(|y| {
            let row = (top..top + view_h)
                .contains(&y)
                .then(|| &self.rows[((y - top) * h / view_h) as usize]);
            (0..width).map(move |x| match row {
                Some(row) if (left..left + view_w).contains(&x) => {
                    row[((x - left) * w / view_w) as usize]
                }
                _ => background,
            })
        });
        display.fill_contiguous(&area, pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::convert::Infallible;
    use embedded_graphics_core::pixelcolor::RgbColor;

    struct TestDisplay([[Rgb565; 6]; 4]);

    impl OriginDimensions for TestDisplay {
        fn size(&self) -> Size {
            Size::new(6, 4)
        }
    }

    impl DrawTarget for TestDisplay {
        type Color = Rgb565;
        type Error = Infallible;

        fn draw_iter<I: IntoIterator<Item = Pixel<Rgb565>>>(
            &mut self,
            pixels: I,
        ) -> Result<(), Self::Error> {
            for Pixel(p, color) in pixels {
                self.0[p.y as usize][p.x as usize] = color;
            }
            Ok(())
        }
    }

    #[test]
    fn mirrors_clips_and_scales_into_a_centered_viewport() {
        let mut screen = TestDisplay([[Rgb565::RED; 6]; 4]);
        let mut canvas = Canvas::<2, 2>::new(Rgb565::BLACK);
        canvas.sprite(0, 0, &["x."], true, |b| {
            (b == b'x').then_some(rgb(0xffffff))
        });
        canvas.present_from(&mut screen, 0, Rgb565::BLUE).unwrap();
        let (b, k, w) = (Rgb565::BLUE, Rgb565::BLACK, Rgb565::WHITE);
        assert_eq!(
            screen.0,
            [
                [b, k, k, w, w, b],
                [b, k, k, w, w, b],
                [b, k, k, k, k, b],
                [b, k, k, k, k, b]
            ]
        );
        canvas.rect(0, 0, 12, 12, w);
        canvas.present_from(&mut screen, 1, b).unwrap();
        assert_eq!(screen.0[1], [b, k, k, w, w, b]);
        assert_eq!(screen.0[2], [b, w, w, w, w, b]);
    }
}
