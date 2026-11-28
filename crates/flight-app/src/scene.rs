use bytemuck::{Pod, Zeroable};
use flight_core::FlightState;
use glam::{Mat4, Quat, Vec3};

use crate::{
    aircraft::{self, FlightEffects},
    environment, hud,
};

pub const TILE: u32 = 32;
const AIRCRAFT: u32 = environment::ATLAS_END;
const HUD: u32 = AIRCRAFT + aircraft::TILE_COUNT;
pub const TILE_COUNT: u32 = HUD + hud::TILE_COUNT;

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

    fn matrix(self, position: Vec3, rotation: Quat, aspect: f32) -> (Mat4, Vec3) {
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
        (projection * Mat4::look_at_lh(eye, target, up), eye)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Vertex {
    pub(crate) position: [f32; 4],
    uv: [f32; 2],
    // Distance fog strength and screen-door coverage, both normalized.
    environment: [f32; 2],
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
    push_quad(vertices, matrix, corners, tile, region, [[0.0, 1.0]; 4]);
}

pub(super) fn quad_with_environment(
    vertices: &mut Vec<Vertex>,
    matrix: Mat4,
    corners: [Vec3; 4],
    tile: u32,
    environment: [[f32; 2]; 4],
) {
    push_quad(
        vertices,
        matrix,
        corners,
        tile,
        [0, 0, TILE, TILE],
        environment,
    );
}

fn push_quad(
    vertices: &mut Vec<Vertex>,
    matrix: Mat4,
    corners: [Vec3; 4],
    tile: u32,
    region: [u32; 4],
    environment: [[f32; 2]; 4],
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
            environment: environment[index],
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
    let (view, eye) = camera.matrix(position, rotation, aspect);
    environment::draw(vertices, camera, view, eye, position, aspect, effects.step);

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
    match tile {
        tile if tile < AIRCRAFT => environment::pixel(tile, x, y),
        tile if tile < HUD => aircraft::pixel(tile - AIRCRAFT, x, y),
        tile => hud::pixel(tile - HUD, x as u32, y as u32),
    }
}
