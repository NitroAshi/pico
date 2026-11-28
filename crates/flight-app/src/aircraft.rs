use std::collections::VecDeque;

use flight_core::FlightState;
use glam::{Mat4, Quat, Vec3};

use crate::scene::{Vertex, horizontal, quad};

pub const LAYERS: u32 = 8;
pub const TILE_COUNT: u32 = LAYERS + 2;
const FLAME: u32 = LAYERS;
const VAPOR: u32 = LAYERS + 1;
const SAMPLE_INTERVAL: u64 = 3;
const TRAIL_LIFETIME: u64 = 84;
const MAX_SAMPLES: usize = (TRAIL_LIFETIME / SAMPLE_INTERVAL) as usize;
const WING_TIPS: [Vec3; 2] = [Vec3::new(-9.75, 0.0, -3.0), Vec3::new(9.75, 0.0, -3.0)];
const NOZZLES: [f32; 2] = [-2.6, 2.6];

struct TrailSample {
    tips: [Vec3; 2],
    step: u64,
    strength: f32,
}

#[derive(Default)]
pub struct FlightEffects {
    pub step: u64,
    trail: VecDeque<TrailSample>,
}

impl FlightEffects {
    pub fn advance(&mut self, state: &FlightState, reset: bool) {
        if reset {
            self.step = 0;
            self.trail.clear();
            return;
        }
        self.step += 1;
        while self
            .trail
            .front()
            .is_some_and(|sample| self.step - sample.step >= TRAIL_LIFETIME)
        {
            self.trail.pop_front();
        }
        if !state.crashed && self.step.is_multiple_of(SAMPLE_INTERVAL) {
            let position = Vec3::from_array(state.position);
            let attitude = rotation(state);
            debug_assert!(self.trail.len() < MAX_SAMPLES);
            self.trail.push_back(TrailSample {
                tips: WING_TIPS.map(|tip| position + attitude * tip),
                step: self.step,
                strength: state.throttle,
            });
        }
    }
}

pub fn rotation(state: &FlightState) -> Quat {
    Quat::from_rotation_y(state.yaw)
        * Quat::from_rotation_x(-state.pitch)
        * Quat::from_rotation_z(-state.roll)
}

pub fn draw_airframe(
    vertices: &mut Vec<Vertex>,
    view: Mat4,
    position: Vec3,
    attitude: Quat,
    base: u32,
) {
    for layer in 0..LAYERS {
        let y = -1.6 + layer as f32 * (3.2 / (LAYERS - 1) as f32);
        let corners = horizontal(0.0, y, 0.0, 12.0, 15.0).map(|point| position + attitude * point);
        quad(vertices, view, corners, base + layer);
    }
}

pub fn draw_effects(
    vertices: &mut Vec<Vertex>,
    view: Mat4,
    state: &FlightState,
    effects: &FlightEffects,
    base: u32,
    external_view: bool,
) {
    for sample in &effects.trail {
        let life = 1.0 - (effects.step - sample.step) as f32 / TRAIL_LIFETIME as f32;
        let extent = 0.8 + (1.0 - life) * 1.6;
        let fade = life * (0.26 + sample.strength * 0.46);
        for tip in sample.tips {
            let begin = vertices.len();
            quad(
                vertices,
                view,
                horizontal(tip.x, tip.y, tip.z, extent, extent * 1.7),
                base + VAPOR,
            );
            for vertex in &mut vertices[begin..] {
                vertex.opacity = fade;
            }
        }
    }
    if external_view && !state.crashed && state.throttle > 0.02 {
        let attitude = rotation(state);
        let position = Vec3::from_array(state.position);
        let flicker = [1.0, 0.85, 0.94][(effects.step % 3) as usize];
        let length = (2.0 + state.throttle * 15.0) * flicker;
        let width = 0.68 + state.throttle * 0.7;
        for x in NOZZLES {
            let corners = horizontal(x, -0.6, -10.8 - length * 0.5, width, length * 0.5)
                .map(|point| position + attitude * point);
            quad(vertices, view, corners, base + FLAME);
        }
    }
}

fn silhouette(layer: u32, x: i32, y: i32) -> bool {
    let dx = (2 * x - 31).abs();
    let hull = (2..29).contains(&y) && dx <= ((y - 1) * 2).min(7) && layer <= 5;
    let wing = layer <= 2 && (12..26).contains(&y) && dx <= ((y - 10) * 3).min((27 - y) * 7);
    let stabilizer = layer <= 3 && (24..29).contains(&y) && dx <= (y - 22) * 3;
    let engine = layer <= 4 && (16..29).contains(&y) && (dx - 7).abs() <= 3;
    let twin_fin = layer >= 3 && (23..28).contains(&y) && (dx - 7).abs() <= 1;
    let canopy = layer >= 5 && (7..15).contains(&y) && dx <= if layer == 7 { 1 } else { 3 };
    hull || wing || stabilizer || engine || twin_fin || canopy
}

pub fn pixel(tile: u32, x: i32, y: i32) -> [u8; 4] {
    let dx = (2 * x - 31).abs();
    if tile == FLAME {
        let width = 13 - y * 12 / 32;
        return if dx > width {
            [0; 4]
        } else if dx <= width / 3 && y < 21 {
            [244, 255, 219, 255]
        } else if dx <= width / 2 {
            [102, 223, 255, 232]
        } else {
            [55, 148, 247, 158]
        };
    }
    if tile == VAPOR {
        let radius = (x - 16).abs() + (y - 16).abs();
        return if radius < 13 && (x * 7 + y * 11) % 5 != 0 {
            [208, 235, 250, if radius < 8 { 205 } else { 98 }]
        } else {
            [0; 4]
        };
    }
    if !silhouette(tile, x, y) {
        return [0; 4];
    }
    if tile >= 5 && (7..15).contains(&y) && dx <= 3 {
        return if y < 10 {
            [149, 231, 245, 255]
        } else {
            [37, 112, 160, 255]
        };
    }
    if !silhouette(tile, x - 1, y) || !silhouette(tile, x + 1, y) || !silhouette(tile, x, y + 1) {
        return [20, 32, 53, 255];
    }
    if dx >= 15 && matches!(y, 17 | 18 | 22) || (tile >= 3 && (23..27).contains(&y) && dx == 7) {
        return [230, 105, 82, 255];
    }
    if y > 24 && (dx - 7).abs() <= 3 {
        return [50, 65, 90, 255];
    }
    let light = tile as u8 * 9 + if x < 16 { 23 } else { 0 };
    if dx <= 1 && y < 14 {
        [202 + light / 2, 222 + light / 3, 238, 255]
    } else {
        [110 + light, 143 + light, 168 + light, 255]
    }
}

#[cfg(test)]
mod tests {
    use flight_core::Simulation;

    use super::*;

    #[test]
    fn respects_sample_lifetime_and_clears_on_reset() {
        let mut state = *Simulation::new().state();
        let mut effects = FlightEffects::default();
        for _ in 0..(TRAIL_LIFETIME * 2) {
            effects.advance(&state, false);
        }
        assert_eq!(effects.trail.len(), MAX_SAMPLES);
        assert_eq!(effects.trail.back().unwrap().step, effects.step);

        state.crashed = true;
        let last = effects.step;
        effects.advance(&state, false);
        assert_eq!(effects.trail.back().unwrap().step, last);
        for _ in 0..TRAIL_LIFETIME {
            effects.advance(&state, false);
        }
        assert!(effects.trail.is_empty());

        state.crashed = false;
        for _ in 0..SAMPLE_INTERVAL {
            effects.advance(&state, false);
        }
        assert!(!effects.trail.is_empty());
        effects.advance(&state, true);
        assert!(effects.trail.is_empty());
        assert_eq!(effects.step, 0);
    }

    #[test]
    fn keeps_old_tips_in_world_coordinates_when_the_aircraft_moves() {
        let mut state = *Simulation::new().state();
        let mut effects = FlightEffects::default();
        for _ in 0..SAMPLE_INTERVAL {
            effects.advance(&state, false);
        }
        let spawn = Vec3::from_array(state.position);
        assert_eq!(effects.trail[0].tips, WING_TIPS.map(|tip| spawn + tip));

        state.position[0] += 20.0;
        state.yaw = 1.0;
        for _ in 0..SAMPLE_INTERVAL {
            effects.advance(&state, false);
        }
        assert_eq!(effects.trail[0].tips, WING_TIPS.map(|tip| spawn + tip));
        assert_eq!(
            effects.trail[1].tips,
            WING_TIPS.map(|tip| Vec3::from_array(state.position) + rotation(&state) * tip),
        );
    }
}
