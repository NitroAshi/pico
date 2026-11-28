use bytemuck::{Pod, Zeroable};
use flight_core::{FlightState, ISLAND_CENTER, ISLAND_HEIGHT, ISLAND_RADIUS, SEA_LEVEL};
use glam::{Mat4, Quat, Vec3};

use crate::{
    aircraft::{self, FlightEffects},
    hud,
};

pub const TILE: u32 = 32;
const AIRCRAFT: u32 = ISLAND_TOP + 1;
const HUD: u32 = AIRCRAFT + aircraft::TILE_COUNT;
pub const TILE_COUNT: u32 = HUD + hud::TILE_COUNT;
const OCEAN: u32 = 0;
const SHORE: u32 = 1;
const ISLAND_TOP: u32 = 7;

#[derive(Clone, Copy, Default)]
pub enum Camera {
    Overhead,
    #[default]
    Chase,
    Cockpit,
}

impl Camera {
    pub fn label(self) -> &'static str {
        match self {
            Self::Overhead => "Overhead",
            Self::Chase => "Chase",
            Self::Cockpit => "Cockpit",
        }
    }

    fn matrix(self, position: Vec3, rotation: Quat, aspect: f32) -> Mat4 {
        let forward = rotation * Vec3::Z;
        let (eye, target, up) = match self {
            Self::Overhead => (position + Vec3::Y * 540.0, position, Vec3::Z),
            Self::Chase => {
                let back = Vec3::new(forward.x, 0.0, forward.z).normalize_or_zero();
                (
                    position - back * 65.0 + Vec3::Y * 26.0,
                    position + back * 35.0,
                    Vec3::Y,
                )
            }
            Self::Cockpit => (
                position + forward * 4.2 + rotation * Vec3::Y * 2.1,
                position + forward * 44.2 + rotation * Vec3::Y * 2.1,
                rotation * Vec3::Y,
            ),
        };
        let projection = match self {
            Self::Overhead => {
                let half_height = 570.0;
                let half_width = half_height * aspect;
                Mat4::orthographic_lh(
                    -half_width,
                    half_width,
                    -half_height,
                    half_height,
                    0.5,
                    3_000.0,
                )
            }
            _ => Mat4::perspective_lh(60_f32.to_radians(), aspect, 0.5, 3_000.0),
        };
        projection * Mat4::look_at_lh(eye, target, up)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    pub(crate) position: [f32; 4],
    uv: [f32; 2],
    pub(crate) opacity: f32,
}

pub(crate) fn quad(vertices: &mut Vec<Vertex>, matrix: Mat4, corners: [Vec3; 4], tile: u32) {
    quad_region(vertices, matrix, corners, tile, [0, 0, TILE, TILE]);
}

pub(crate) fn quad_region(
    vertices: &mut Vec<Vertex>,
    matrix: Mat4,
    corners: [Vec3; 4],
    tile: u32,
    region: [u32; 4],
) {
    let atlas_width = (TILE * TILE_COUNT) as f32;
    let [x, y, width, height] = region;
    let x = (tile * TILE + x) as f32;
    let y = y as f32;
    let left = x / atlas_width;
    let right = (x + width as f32) / atlas_width;
    let top = y / TILE as f32;
    let bottom = (y + height as f32) / TILE as f32;
    let uv = [[left, top], [right, top], [right, bottom], [left, bottom]];
    for index in [0, 1, 2, 0, 2, 3] {
        vertices.push(Vertex {
            position: (matrix * corners[index].extend(1.0)).to_array(),
            uv: uv[index],
            opacity: 1.0,
        });
    }
}

pub(crate) fn horizontal(x: f32, y: f32, z: f32, half_x: f32, half_z: f32) -> [Vec3; 4] {
    [
        Vec3::new(x - half_x, y, z + half_z),
        Vec3::new(x + half_x, y, z + half_z),
        Vec3::new(x + half_x, y, z - half_z),
        Vec3::new(x - half_x, y, z - half_z),
    ]
}

pub fn build(
    vertices: &mut Vec<Vertex>,
    state: &FlightState,
    camera: Camera,
    aspect: f32,
    effects: &FlightEffects,
) -> [u32; 2] {
    vertices.clear();
    let position = Vec3::from_array(state.position);
    let rotation = aircraft::rotation(state);
    let view = camera.matrix(position, rotation, aspect);
    let [x, z] = ISLAND_CENTER;

    const WATER_TILE: f32 = 400.0;
    let water_x = (position.x / WATER_TILE).floor() * WATER_TILE;
    let water_z = (position.z / WATER_TILE).floor() * WATER_TILE;
    for row in -4..=5 {
        for column in -4..=5 {
            let x = water_x + column as f32 * WATER_TILE;
            let z = water_z + row as f32 * WATER_TILE;
            quad(
                vertices,
                view,
                horizontal(x, SEA_LEVEL, z, 200.0, 200.0),
                OCEAN,
            );
        }
    }

    for layer in 0..=6 {
        let y = SEA_LEVEL + (ISLAND_HEIGHT - SEA_LEVEL) * layer as f32 / 6.0;
        let tile = if layer == 6 {
            ISLAND_TOP
        } else {
            SHORE + layer
        };
        quad(
            vertices,
            view,
            horizontal(x, y, z, ISLAND_RADIUS, ISLAND_RADIUS),
            tile,
        );
    }

    let external_view = !matches!(camera, Camera::Cockpit);
    if external_view {
        aircraft::draw_airframe(vertices, view, position, rotation, AIRCRAFT);
    }
    let world_end = vertices.len() as u32;
    aircraft::draw_effects(vertices, view, state, effects, AIRCRAFT, external_view);
    let effects_end = vertices.len() as u32;
    hud::draw(vertices, state, camera, HUD);
    [world_end, effects_end]
}

pub fn atlas() -> Vec<u8> {
    let mut rgba = Vec::with_capacity((TILE * TILE * TILE_COUNT * 4) as usize);
    for y in 0..TILE {
        for tile in 0..TILE_COUNT {
            for x in 0..TILE {
                rgba.extend(pixel(tile, x as i32, y as i32));
            }
        }
    }
    rgba
}

fn pixel(tile: u32, x: i32, y: i32) -> [u8; 4] {
    let noise = (x * 19 + y * 11 + x * y * 7).rem_euclid(17) as u8;
    match tile {
        OCEAN if y % 9 == 3 && (x + y * 3) % 17 < 6 => [58, 126, 149, 255],
        OCEAN => [34, 95 + noise / 3, 123 + noise / 3, 255],
        SHORE..=ISLAND_TOP => {
            let (dx, dy) = (x as f32 - 15.5, y as f32 - 15.5);
            let radius = dx.hypot(dy);
            if radius > 15.7 - (noise % 3) as f32 * 0.25 {
                [0; 4]
            } else if tile == SHORE || tile == ISLAND_TOP && radius > 13.1 {
                [191 + noise, 149 + noise, 89 + noise, 255]
            } else if tile == ISLAND_TOP {
                [53 + noise, 106 + noise * 2, 58 + noise, 255]
            } else {
                [91 + noise + tile as u8 * 6, 70 + noise, 53 + noise, 255]
            }
        }
        tile if tile < HUD => aircraft::pixel(tile - AIRCRAFT, x, y),
        tile => hud::pixel(tile - HUD, x as u32, y as u32),
    }
}
