use std::fmt::{self, Write};

use flight_core::{FlightState, SEA_LEVEL};
use glam::{Mat4, Vec3};

use crate::renderer::PIXEL_FRAME;
use crate::scene::{Camera, Vertex, quad_region};

pub const TILE_COUNT: u32 = 2;
const FONT: u32 = 0;
const ART: u32 = 1;
const PANEL: [u32; 4] = [0, 0, 8, 8];
const SPEED: [u32; 4] = [8, 0, 8, 8];
const ALTITUDE: [u32; 4] = [16, 0, 8, 8];
const THROTTLE: [u32; 4] = [24, 0, 8, 8];
const VIEW: [u32; 4] = [0, 8, 8, 8];
const RETICLE: [u32; 4] = [8, 8, 8, 8];
const ACCENT: [u32; 4] = [16, 8, 1, 1];
const TRACK: [u32; 4] = [17, 8, 1, 1];
const BASE: [u32; 4] = [18, 8, 1, 1];
const GLYPHS: &[(u8, [u8; 5])] = &[
    (b'0', [7, 5, 5, 5, 7]),
    (b'1', [2, 6, 2, 2, 7]),
    (b'2', [7, 1, 7, 4, 7]),
    (b'3', [7, 1, 7, 1, 7]),
    (b'4', [5, 5, 7, 1, 1]),
    (b'5', [7, 4, 7, 1, 7]),
    (b'6', [7, 4, 7, 5, 7]),
    (b'7', [7, 1, 2, 2, 2]),
    (b'8', [7, 5, 7, 5, 7]),
    (b'9', [7, 5, 7, 1, 7]),
    (b'A', [2, 5, 7, 5, 5]),
    (b'C', [7, 4, 4, 4, 7]),
    (b'D', [6, 5, 5, 5, 6]),
    (b'E', [7, 4, 6, 4, 7]),
    (b'H', [5, 5, 7, 5, 5]),
    (b'I', [7, 2, 2, 2, 7]),
    (b'K', [5, 5, 6, 5, 5]),
    (b'L', [4, 4, 4, 4, 7]),
    (b'O', [7, 5, 5, 5, 7]),
    (b'P', [6, 5, 6, 4, 4]),
    (b'R', [6, 5, 6, 5, 5]),
    (b'S', [7, 4, 7, 1, 7]),
    (b'T', [7, 2, 2, 2, 2]),
    (b'V', [5, 5, 5, 5, 2]),
    (b'%', [5, 1, 2, 4, 5]),
];

pub fn draw(vertices: &mut Vec<Vertex>, state: &FlightState, camera: Camera, base: u32) {
    let mut hud = Hud { vertices, base };
    if matches!(camera, Camera::Cockpit) {
        hud.art(0, 209, 360, 16, BASE);
        hud.art(175, 107, 10, 10, RETICLE);
    }

    hud.panel(9, 9, 74, 15);
    hud.art(14, 12, 8, 8, VIEW);
    hud.text(27, 14, 1, camera.label());

    let gauges = [
        (9, b"SPD", SPEED, state.speed),
        (77, b"ALT", ALTITUDE, state.position[1] - SEA_LEVEL),
        (273, b"THR", THROTTLE, state.throttle * 100.0),
    ];
    for (x, label, icon, value) in gauges {
        let width = if label == b"THR" { 78 } else { 62 };
        hud.panel(x, 188, width, 27);
        hud.art(x + 5, 193, 8, 8, icon);
        hud.text(x + 17, 194, 1, std::str::from_utf8(label).unwrap());
        let mut readout = Readout::default();
        write!(&mut readout, "{}", value.round().clamp(0.0, 9999.0) as u32).unwrap();
        if label == b"THR" {
            readout.write_char('%').unwrap();
        }
        hud.text(x + 17, 202, 2, readout.as_str());
    }

    hud.art(328, 194, 16, 3, TRACK);
    let filled = (state.throttle.clamp(0.0, 1.0) * 16.0).round() as u32;
    if filled != 0 {
        hud.art(328, 194, filled, 3, ACCENT);
    }
}

#[derive(Default)]
struct Readout {
    bytes: [u8; 5],
    len: usize,
}

impl Readout {
    fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len]).unwrap()
    }
}

impl Write for Readout {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let end = self.len + text.len();
        self.bytes
            .get_mut(self.len..end)
            .ok_or(fmt::Error)?
            .copy_from_slice(text.as_bytes());
        self.len = end;
        Ok(())
    }
}

struct Hud<'a> {
    vertices: &'a mut Vec<Vertex>,
    base: u32,
}

impl Hud<'_> {
    fn sprite(&mut self, screen: [u32; 4], tile: u32, region: [u32; 4]) {
        let [x, y, width, height] = screen;
        let x0 = x as f32 * 2.0 / PIXEL_FRAME.width as f32 - 1.0;
        let x1 = (x + width) as f32 * 2.0 / PIXEL_FRAME.width as f32 - 1.0;
        let y0 = 1.0 - y as f32 * 2.0 / PIXEL_FRAME.height as f32;
        let y1 = 1.0 - (y + height) as f32 * 2.0 / PIXEL_FRAME.height as f32;
        quad_region(
            self.vertices,
            Mat4::IDENTITY,
            [
                Vec3::new(x0, y0, 0.0),
                Vec3::new(x1, y0, 0.0),
                Vec3::new(x1, y1, 0.0),
                Vec3::new(x0, y1, 0.0),
            ],
            self.base + tile,
            region,
        );
    }

    fn art(&mut self, x: u32, y: u32, width: u32, height: u32, region: [u32; 4]) {
        self.sprite([x, y, width, height], ART, region);
    }

    fn panel(&mut self, x: u32, y: u32, width: u32, height: u32) {
        self.art(x, y, 3, 3, [0, 0, 3, 3]);
        self.art(x + 3, y, width - 6, 3, [3, 0, 2, 3]);
        self.art(x + width - 3, y, 3, 3, [5, 0, 3, 3]);
        self.art(x, y + 3, 3, height - 6, [0, 3, 3, 2]);
        self.art(x + 3, y + 3, width - 6, height - 6, [3, 3, 2, 2]);
        self.art(x + width - 3, y + 3, 3, height - 6, [5, 3, 3, 2]);
        self.art(x, y + height - 3, 3, 3, [0, 5, 3, 3]);
        self.art(x + 3, y + height - 3, width - 6, 3, [3, 5, 2, 3]);
        self.art(x + width - 3, y + height - 3, 3, 3, [5, 5, 3, 3]);
    }

    fn text(&mut self, x: u32, y: u32, scale: u32, text: &str) {
        for (column, letter) in text.bytes().enumerate() {
            if let Some(index) = GLYPHS
                .iter()
                .position(|(glyph, _)| *glyph == letter.to_ascii_uppercase())
            {
                let index = index as u32;
                self.sprite(
                    [x + column as u32 * 4 * scale, y, 3 * scale, 5 * scale],
                    FONT,
                    [(index % 8) * 4, (index / 8) * 6, 3, 5],
                );
            }
        }
    }
}

pub fn pixel(tile: u32, x: u32, y: u32) -> [u8; 4] {
    const INK: [u8; 4] = [223, 246, 244, 255];
    const MINT: [u8; 4] = [100, 224, 208, 255];
    const OUTLINE: [u8; 4] = [48, 98, 115, 255];
    const NAVY: [u8; 4] = [10, 27, 46, 238];
    if tile == FONT {
        let index = (y / 6) * 8 + (x / 4);
        let col = x % 4;
        let row = y % 6;
        if col < 3
            && row < 5
            && GLYPHS
                .get(index as usize)
                .is_some_and(|(_, mask)| mask[row as usize] & (4 >> col) != 0)
        {
            return INK;
        }
        return [0; 4];
    }
    if x < PANEL[2] && y < PANEL[3] {
        let edge = x.min(7 - x) + y.min(7 - y);
        return match edge {
            0 => [0; 4],
            1 | 2 if x < 2 || y < 2 => MINT,
            1 | 2 => OUTLINE,
            _ if x == 0 || x == 7 || y == 0 || y == 7 => OUTLINE,
            _ => NAVY,
        };
    }
    if y == 8 {
        match x {
            16 => return MINT,
            17 => return OUTLINE,
            18 => return NAVY,
            _ => {}
        }
    }
    let icon = y / 8 * 4 + x / 8;
    let shape: [u8; 8] = match icon {
        1 => [0, 4, 12, 28, 56, 16, 32, 0],
        2 => [0, 16, 56, 124, 16, 16, 16, 0],
        3 => [0, 8, 24, 52, 54, 54, 24, 0],
        4 => [0, 108, 68, 16, 8, 34, 54, 0],
        5 => [0, 0, 16, 0, 102, 0, 16, 0],
        _ => [0; 8],
    };
    if shape[(y % 8) as usize] & (0x80 >> (x % 8)) != 0 {
        return if icon == 5 {
            [175, 246, 227, 224]
        } else {
            MINT
        };
    }
    [0; 4]
}

#[cfg(test)]
mod tests {
    use flight_core::Simulation;

    use super::*;

    #[test]
    fn hud_stays_inside_canvas_and_clear_of_the_center() {
        let mut vertices = Vec::new();
        for camera in [Camera::Overhead, Camera::Chase, Camera::Cockpit] {
            vertices.clear();
            draw(&mut vertices, Simulation::new().state(), camera, 0);
            for vertex in &vertices {
                let [x, y, z, w] = vertex.position;
                assert!((-1.0..=1.0).contains(&x) && (-1.0..=1.0).contains(&y));
                assert_eq!((z, w), (0.0, 1.0));
                assert!(x.abs() < 0.04 || y.abs() > 0.6);
            }
        }
    }
}
