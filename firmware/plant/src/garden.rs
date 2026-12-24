// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use crate::Frame;
use arksync_knot::plant::PlantState;
use arksync_pixel_art::{rgb, Rgb565};

const INK: Rgb565 = rgb(0x100f27);
const LEAF: &[&str] = &[
    "########............",
    "#hhhhhll####........",
    "#hwwhhhhllll##......",
    "#lhhwwwhhhllll#.....",
    "#glhhlwwhhlllll#....",
    ".#gllhhlwhhlggll#...",
    ".#gglllllwwllggg#...",
    "..#ggggllllwhlggg#..",
    "..#dggggggllwhlgg#..",
    "...#ddggggggllhlg#..",
    "....##ddgggggglhg#..",
    "......###ddggggglg#.",
    ".........####dddgg#.",
    ".............####lg#",
    ".................###",
];

const WILTED_LEAF: &[&str] = &[
    ".......########.....",
    ".....##hhhhhlll##...",
    "...##hhwwwhhhhhll#..",
    "..#lhwwlllhhhhhhlg#.",
    ".#lhwhgggghlllllllg#",
    ".#lwhggddggllllggdg#",
    "#lhhggd##ddgggdd###.",
    "#llggd#..######.....",
    "#llgd#..............",
    "#lgd#...............",
    "#lg#................",
    "#gd#................",
    "#d#.................",
    ".#..................",
];

const FLOWER: &[&str] = &[
    ".......#####.......",
    "......#wwwww#......",
    "..####wwwwwww####..",
    ".#wwww#wwwww#wwww#.",
    ".#wwwww#www#wwwww#.",
    ".#wwwwwwssswwwwww#.",
    "..#wwwsoooooswww#..",
    ".##sssowwyyyosss##.",
    "#wwwwsowyyyyoswwww#",
    "#wwwwsoyyyyaoswwww#",
    "#wwwwsoyyyaaoswwww#",
    ".##sssoaaaaaosss##.",
    "..#wwwsoooooswww#..",
    ".#wwwwwsssswwwwww#.",
    ".#wwwss#www#sswww#.",
    ".#wsss#wwwww#sssw#.",
    "..####wwwwwww####..",
    "......#sssss#......",
    ".......#####.......",
];

const BENT_FLOWER: &[&str] = &[
    "......######......",
    "....##gggggg##....",
    "...#gggllllggg#...",
    "..#dglllhhlllgd#..",
    ".#ddglhhllhhllgd#.",
    ".##gglsggggsllg##.",
    "#ss##ss####ss##ss#",
    "#swsswws##swwssws#",
    "#swsswwsyyswwssws#",
    "#sswswwsaaswwswss#",
    ".#ssswwsooswwsss#.",
    "..##swss##ssws##..",
    "....#ss#..#ss#....",
    ".....##....##.....",
];

fn foliage(c: u8, dry: bool) -> Option<Rgb565> {
    let (deep, green, light, highlight) = if dry {
        (0x844839, 0xbc6c36, 0xe59a42, 0xffc657)
    } else {
        (0x11615b, 0x19986a, 0x52cf70, 0xa2ed65)
    };
    Some(match c {
        b'#' => INK,
        b'd' => rgb(deep),
        b'g' => rgb(green),
        b'l' => rgb(light),
        b'h' => rgb(highlight),
        b'w' => rgb(0xfffadc),
        b's' => rgb(if dry { 0xf0b283 } else { 0xffc4ac }),
        b'o' => rgb(0xb35232),
        b'y' => rgb(0xffca32),
        b'a' => rgb(0xfa8d26),
        _ => return None,
    })
}

fn sky(f: &mut Frame, dry: bool) {
    let sky = if dry {
        [0x251d41, 0x342247, 0x46284d, 0x603055, 0x85405b, 0xa85161]
    } else {
        [0x141d41, 0x192750, 0x20345e, 0x25416b, 0x285777, 0x306d83]
    };
    for (i, shade) in sky.into_iter().enumerate() {
        f.rect(0, i * 10, 80, 10, rgb(shade));
        if i > 0 {
            for x in (i % 2..80).step_by(2) {
                f.rect(x, i * 10 - 1, 1, 1, rgb(shade));
            }
        }
    }
    for (x, y) in [
        (7, 18),
        (12, 42),
        (23, 8),
        (31, 3),
        (57, 14),
        (68, 27),
        (74, 7),
        (70, 45),
        (8, 33),
        (54, 4),
    ] {
        f.rect(x, y, 1, 1, rgb(0xd0bfa1));
    }
    for (x, y) in [(12, 11), (63, 8), (6, 27), (69, 37), (18, 48)] {
        f.rect(x, y - 2, 1, 5, rgb(0xffcb66));
        f.rect(x - 2, y, 5, 1, rgb(0xffcb66));
        f.rect(x, y, 1, 1, rgb(0xffffdf));
    }
    let ground = if dry { 0x452542 } else { 0x13304a };
    f.rect(0, 55, 80, 9, rgb(ground));
    for (x, y, w) in [
        (0, 52, 7),
        (5, 53, 12),
        (13, 54, 9),
        (57, 54, 9),
        (62, 52, 10),
        (70, 50, 10),
    ] {
        f.rect(x, y, w, 55 - y, rgb(ground));
    }
    for (x, y, w) in [
        (3, 57, 9),
        (14, 56, 4),
        (9, 60, 6),
        (64, 58, 8),
        (72, 56, 3),
        (57, 61, 6),
    ] {
        f.rect(x, y, w, 1, rgb(if dry { 0x723454 } else { 0x235471 }));
    }
    f.rect(19, 58, 42, 2, INK);
    f.rect(23, 57, 34, 4, INK);
}

fn pot(f: &mut Frame, dry: bool) {
    // Tapered clay body and rolled rim.
    let clay = rgb(0xf98154);
    for y in 42..60 {
        let inset = (y - 42) / 5;
        let x = 25 + inset;
        f.rect(x - 1, y, 82 - 2 * x, 1, INK);
        if y < 59 {
            f.rect(x, y, 80 - 2 * x, 1, rgb(0xb74a49));
            f.rect(
                x,
                y,
                76 - 2 * x,
                1,
                if y < 57 { clay } else { rgb(0xdb6045) },
            );
            f.rect(x + 1, y, 2, 1, rgb(0xffb565));
        }
    }
    f.rect(22, 39, 36, 6, INK);
    f.rect(23, 38, 34, 6, INK);
    f.rect(23, 40, 34, 4, rgb(0xc14a44));
    f.rect(24, 40, 30, 3, clay);
    f.rect(24, 40, 31, 1, rgb(0xffc677));
    f.rect(25, 41, 4, 1, rgb(0xffdf98));
    f.rect(31, 41, 1, 1, rgb(0xffdf98));
    f.rect(26, 45, 28, 2, rgb(0xc14a44));
    // Soil and small stones.
    f.rect(26, 37, 28, 2, INK);
    f.rect(30, 36, 19, 1, INK);
    f.rect(27, 38, 25, 1, rgb(0x6a3540));
    for (x, y) in [(29, 38), (33, 37), (45, 38), (48, 37)] {
        f.rect(x, y, 2, 1, rgb(0xcb8051));
    }
    for (x, mirror) in [(31, false), (45, true)] {
        if dry {
            f.sprite(x, 49, &["...##", ".###.", "#...."], mirror, |c| {
                (c == b'#').then_some(INK)
            });
        } else {
            f.rect(x + 1, 48, 3, 5, INK);
            f.rect(x + 1, 49, 1, 1, rgb(0xfffbe0));
        }
        f.rect(if mirror { 48 } else { 29 }, 53, 3, 2, rgb(0xf34a61));
    }
    if dry {
        f.rect(38, 52, 4, 1, INK);
        f.rect(37, 53, 1, 1, INK);
        f.rect(42, 53, 1, 1, INK);
    } else {
        f.rect(37, 51, 6, 3, INK);
        f.rect(38, 54, 4, 1, INK);
        f.rect(38, 53, 4, 1, rgb(0xff5972));
    }
}

pub fn draw(f: &mut Frame, state: PlantState) {
    let dry = state == PlantState::Thirsty;
    sky(f, dry);
    pot(f, dry);
    let palette = |c| foliage(c, dry);
    let stem = if dry { rgb(0xd6ac53) } else { rgb(0x60ce70) };
    f.rect(37, 16, 6, 23, INK);
    f.rect(39, 16, 2, 23, stem);
    if dry {
        for (x, y, w) in [
            (38, 14, 6),
            (40, 12, 6),
            (43, 11, 8),
            (49, 13, 5),
            (51, 15, 5),
        ] {
            f.rect(x, y, w, 5, INK);
        }
        for (x, y, w) in [
            (39, 16, 4),
            (41, 14, 5),
            (44, 13, 6),
            (49, 15, 3),
            (51, 17, 3),
        ] {
            f.rect(x, y, w, 2, stem);
        }
        f.sprite(18, 18, WILTED_LEAF, false, palette);
        f.sprite(44, 31, WILTED_LEAF, true, palette);
        f.sprite(17, 30, WILTED_LEAF, false, palette);
        f.rect(36, 22, 3, 2, stem);
        f.rect(35, 34, 4, 2, stem);
        f.rect(41, 34, 5, 2, stem);
        f.sprite(46, 17, BENT_FLOWER, false, palette);
    } else {
        f.sprite(17, 12, LEAF, false, palette);
        f.sprite(43, 13, LEAF, true, palette);
        f.sprite(17, 24, LEAF, false, palette);
        f.sprite(43, 23, LEAF, true, palette);
        for (x, y) in [(35, 25), (41, 26), (35, 36), (41, 35)] {
            f.rect(x, y, 4, 2, stem);
        }
        f.sprite(30, 3, FLOWER, false, palette);
    }
}
