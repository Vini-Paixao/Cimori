// SPDX-License-Identifier: GPL-3.0
// Copyright (C) 2026 caliberda (https://github.com/cesarkali)
//! Mac Island & Dock 3.4.0's Vice theme (kVicePalettes and VicePaletteOf).

/// Start, middle and end of the neon edge, followed by the icon color.
pub const PALETTES: [[(u8, u8, u8); 4]; 5] = [
    [(143, 97, 255), (255, 79, 163), (255, 158, 82), (84, 222, 232)], // Sunset
    [(0, 230, 255), (255, 61, 158), (158, 92, 255), (77, 235, 255)], // Miami
    [(51, 115, 255), (230, 64, 255), (255, 115, 191), (199, 173, 255)], // Synthwave
    [(179, 255, 51), (56, 255, 107), (255, 235, 56), (115, 255, 140)], // Toxic
    [(255, 46, 51), (255, 128, 31), (255, 217, 64), (255, 194, 77)], // Inferno
];

pub const OWN: usize = 5;

pub fn palette(choice: usize, own: (u8, u8, u8)) -> [(u8, u8, u8); 4] {
    if choice != OWN {
        return PALETTES[choice.min(PALETTES.len() - 1)];
    }

    let [r, g, b] = [own.0, own.1, own.2].map(|part| f32::from(part) / 255.0);
    let top = r.max(g).max(b);
    let range = top - r.min(g).min(b);
    let hue = if range == 0.0 {
        0.0
    } else if top == r {
        (g - b) / range
    } else if top == g {
        2.0 + (b - r) / range
    } else {
        4.0 + (r - g) / range
    };
    // Even a gray or dark color gets a neon's saturation and brightness (VicePaletteOf).
    let saturation = if top == 0.0 { 0.75 } else { (range / top).max(0.75) };
    let value = top.max(0.95);
    let mut colors = [-40.0, 0.0, 40.0, 180.0].map(|turn| {
        let h = (hue + turn / 60.0).rem_euclid(6.0);
        [5.0, 3.0, 1.0].map(|offset| {
            let n = (offset + h) % 6.0;
            value * (1.0 - saturation * n.min(4.0 - n).clamp(0.0, 1.0))
        })
    });
    for part in &mut colors[3] {
        *part += (1.0 - *part) * 0.35;
    }
    colors.map(|parts| {
        let [r, g, b] = parts.map(|part| (part * 255.0).round() as u8);
        (r, g, b)
    })
}

/// The edge's position around one cycle: eight seconds at 50% speed.
pub fn neon_phase(now_ms: i64, speed: u32) -> f32 {
    let ticks = (i128::from(now_ms) * i128::from(speed.max(1))).rem_euclid(400_000);
    ticks as f32 / 400_000.0
}
