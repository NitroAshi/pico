use bytemuck::{Pod, Zeroable};
use flight_core::{FlightState, ISLAND_CENTER, ISLAND_HEIGHT, ISLAND_RADIUS, SEA_LEVEL};
use glam::{Mat4, Quat, Vec3};

pub const TILE: u32 = 32;
pub const TILE_COUNT: u32 = 15;
const OCEAN: u32 = 0;
const SHORE: u32 = 1;
const ISLAND_TOP: u32 = 7;
const PLANE: u32 = 8;
const DARK: u32 = 13;
const LIGHT: u32 = 14;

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
    position: [f32; 4],
    uv: [f32; 2],
}

fn quad(vertices: &mut Vec<Vertex>, matrix: Mat4, corners: [Vec3; 4], tile: u32) {
    let atlas_width = (TILE * TILE_COUNT) as f32;
    let start = (tile as f32 * TILE as f32 + 0.5) / atlas_width;
    let end = ((tile + 1) as f32 * TILE as f32 - 0.5) / atlas_width;
    let uv = [[start, 0.0], [end, 0.0], [end, 1.0], [start, 1.0]];
    for index in [0, 1, 2, 0, 2, 3] {
        vertices.push(Vertex {
            position: (matrix * corners[index].extend(1.0)).to_array(),
            uv: uv[index],
        });
    }
}

fn horizontal(x: f32, y: f32, z: f32, half_x: f32, half_z: f32) -> [Vec3; 4] {
    [
        Vec3::new(x - half_x, y, z + half_z),
        Vec3::new(x + half_x, y, z + half_z),
        Vec3::new(x + half_x, y, z - half_z),
        Vec3::new(x - half_x, y, z - half_z),
    ]
}

fn overlay(vertices: &mut Vec<Vertex>, x: f32, y: f32, w: f32, h: f32, tile: u32) {
    quad(
        vertices,
        Mat4::IDENTITY,
        [
            Vec3::new(x, y + h, 0.0),
            Vec3::new(x + w, y + h, 0.0),
            Vec3::new(x + w, y, 0.0),
            Vec3::new(x, y, 0.0),
        ],
        tile,
    );
}

pub fn build(vertices: &mut Vec<Vertex>, state: &FlightState, camera: Camera, aspect: f32) {
    vertices.clear();
    let position = Vec3::from_array(state.position);
    let rotation = Quat::from_rotation_y(state.yaw)
        * Quat::from_rotation_x(-state.pitch)
        * Quat::from_rotation_z(-state.roll);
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

    if matches!(camera, Camera::Cockpit) {
        overlay(vertices, -1.0, -1.0, 2.0, 0.23, DARK);
        overlay(vertices, -0.09, -0.006, 0.18, 0.012, LIGHT);
        overlay(vertices, -0.004 / aspect, -0.05, 0.008 / aspect, 0.1, LIGHT);
    } else {
        for layer in 0..5 {
            let corners = horizontal(0.0, (layer as f32 - 2.0) * 0.8, 0.0, 12.0, 15.0)
                .map(|corner| position + rotation * corner);
            quad(vertices, view, corners, PLANE + layer);
        }
    }
    overlay(vertices, -0.94, -0.9, 0.36, 0.042, DARK);
    overlay(vertices, -0.93, -0.892, state.throttle * 0.34, 0.026, LIGHT);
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
        PLANE..=12 => {
            let layer = tile - PLANE;
            let center = (x * 2 - 31).abs();
            let body = (3..29).contains(&y) && center <= (y - 2).min(7) && center <= 31 - y;
            let wing = (11..20).contains(&y) && center <= (y - 9) * 5 && layer <= 1;
            let tail = (23..29).contains(&y) && center <= 11 && layer <= 2;
            let fin = (21..28).contains(&y) && center <= 1 && layer >= 3;
            let canopy = (8..15).contains(&y) && center <= 3 && layer == 4;
            if canopy {
                [77, 173 + noise, 198 + noise, 255]
            } else if fin || tail || (wing && center > 19) {
                [218, 115 + noise, 53, 255]
            } else if (body && layer < 4) || wing {
                [
                    150 + noise + layer as u8 * 19,
                    159 + noise,
                    166 + noise,
                    255,
                ]
            } else {
                [0; 4]
            }
        }
        DARK => [16, 40, 51, 255],
        LIGHT => [195, 242, 214, 255],
        _ => unreachable!(),
    }
}
