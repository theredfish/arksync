// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::Frame;
use arksync_pixel_art::rgb;

pub const TOP: usize = 64;

// Each byte is one six-pixel row, most significant visible bit first.
const DIGITS: [[u8; 9]; 10] = [
    [30, 63, 51, 51, 51, 51, 51, 63, 30],
    [12, 28, 60, 12, 12, 12, 12, 63, 63],
    [30, 63, 51, 3, 6, 12, 24, 63, 63],
    [62, 63, 3, 3, 30, 3, 3, 63, 62],
    [6, 14, 30, 54, 54, 63, 63, 6, 6],
    [63, 63, 48, 62, 63, 3, 3, 63, 62],
    [14, 30, 48, 62, 63, 51, 51, 63, 30],
    [63, 63, 3, 6, 6, 12, 12, 24, 24],
    [30, 63, 51, 51, 30, 51, 51, 63, 30],
    [30, 63, 51, 51, 63, 31, 3, 30, 28],
];

const DROP: &[&str] = &[
    "....a....",
    "...aba...",
    "...aba...",
    "..abbba..",
    "..abbba..",
    ".abbbcca.",
    "abwwwbcca",
    "abwwbbcca",
    "abbbbccca",
    ".accccca.",
    "..aaaaa..",
];

const PERCENT: &[&str] = &[
    ".##...##", "#..#..##", "#..#.##.", ".##.##..", "...##...", "..##.##.", ".##.#..#", "##..#..#",
    "##...##.",
];

fn digit(frame: &mut Frame, x: usize, n: u16) {
    for (row, bits) in DIGITS[n as usize].iter().enumerate() {
        for col in 0..6 {
            if bits & (32 >> col) != 0 {
                frame.rect(x + col, TOP + 4 + row, 1, 1, rgb(0xfff6dc));
            }
        }
    }
}

pub fn draw(frame: &mut Frame, value: Option<u16>) {
    frame.rect(0, TOP, 80, 16, rgb(0x10152d));
    frame.rect(0, TOP, 80, 1, rgb(0x374568));
    let tenths = value.unwrap_or_default();
    let whole = tenths / 10;
    let fraction = tenths % 10;
    let digits = if whole == 100 {
        3
    } else if whole >= 10 || value.is_none() {
        2
    } else {
        1
    };
    let width = 13 + digits * 8 + if fraction > 0 { 12 } else { 0 } + 9;
    let mut x = (80 - width) / 2;
    frame.sprite(x, TOP + 3, DROP, false, |c| {
        Some(rgb(match c {
            b'a' => 0x9aefff,
            b'b' => 0x3ecbff,
            b'c' => 0x3877ea,
            b'w' => 0xf6ffff,
            _ => return None,
        }))
    });
    x += 13;
    for divisor in [100, 10, 1].into_iter().skip(3 - digits) {
        if value.is_some() {
            digit(frame, x, whole / divisor % 10);
        } else {
            frame.rect(x, TOP + 8, 6, 2, rgb(0xfff6dc));
        }
        x += 8;
    }
    if fraction > 0 {
        frame.rect(x, TOP + 11, 2, 2, rgb(0xfff6dc));
        digit(frame, x + 4, fraction);
        x += 12;
    }
    frame.sprite(x + 1, TOP + 4, PERCENT, false, |c| {
        (c == b'#').then_some(rgb(0x9aefff))
    });
}
