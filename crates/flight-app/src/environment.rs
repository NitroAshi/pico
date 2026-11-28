use flight_core::{ISLAND_CENTER, ISLAND_HEIGHT, ISLAND_RADIUS, SEA_LEVEL};
use glam::{Mat4, Vec2, Vec3, Vec4};

use crate::scene::{Camera, TILE, Vertex, horizontal, quad_with_environment};

const SOURCE_SIZE: usize = 16;
const SOURCE_COUNT: usize = 7;
// Ethan's original Canvas pixels, top row first and no preview scale or labels.
const SOURCE_RGBA: &[u8; SOURCE_SIZE * SOURCE_SIZE * SOURCE_COUNT * 4] =
    include_bytes!("../assets/island-tiles-16.rgba");

const DEEP: usize = 0;
const WATER: usize = 1;
const FOAM: usize = 2;
const SAND: usize = 3;
const GRASS: usize = 4;
const ROCK: usize = 5;
const PALM_SIDE: usize = 6;

const SOURCE_START: u32 = 15;
const WATER_START: u32 = SOURCE_START + SOURCE_COUNT as u32;
const WATER_VARIANTS: u32 = 8;
const GLINT_START: u32 = WATER_START + WATER_VARIANTS;
const ISLAND_START: u32 = GLINT_START + WATER_VARIANTS;
const ISLAND_LAYERS: u32 = 3;
const PALM_START: u32 = ISLAND_START + ISLANDS.len() as u32 * ISLAND_LAYERS;
const PALM_LAYERS: u32 = 5;
const CLOUD_START: u32 = PALM_START + PALM_LAYERS;
const CLOUD_LAYERS: u32 = 4;
const SKY_START: u32 = CLOUD_START + CLOUD_LAYERS;
pub(super) const ATLAS_END: u32 = SKY_START + SKY_COLORS.len() as u32;

const FOG_NEAR: f32 = 780.0;
const FOG_FAR: f32 = 2_250.0;
const BACKDROP_HIDDEN: f32 = 230.0;
const BACKDROP_VISIBLE: f32 = 380.0;
const WATER_CELL: f32 = 160.0;
// Matches the fog color in sprites.wgsl at the horizon.
const SKY_COLORS: [[u8; 3]; 7] = [
    [168, 200, 207],
    [157, 197, 212],
    [139, 186, 210],
    [115, 168, 197],
    [91, 148, 184],
    [72, 128, 170],
    [51, 103, 149],
];

struct Island {
    center: [f32; 2],
    radius: [f32; 2],
    height: f32,
    seed: u32,
}

const ISLANDS: [Island; 3] = [
    Island {
        center: ISLAND_CENTER,
        radius: [ISLAND_RADIUS; 2],
        height: ISLAND_HEIGHT,
        seed: 17,
    },
    Island {
        center: [-305.0, 495.0],
        radius: [88.0, 52.0],
        height: 17.0,
        seed: 41,
    },
    Island {
        center: [385.0, 675.0],
        radius: [104.0, 65.0],
        height: 26.0,
        seed: 83,
    },
];

const PALMS: [[f32; 3]; 7] = [
    [-50.0, 22.0, 10.0],
    [-43.0, 33.0, 9.5],
    [-28.0, 27.0, 9.0],
    [-39.0, -10.0, 8.5],
    [7.0, 47.0, 11.0],
    [19.0, 42.0, 9.5],
    [36.0, -21.0, 8.0],
];

const CLOUDS: [[f32; 5]; 6] = [
    [-240.0, 170.0, 370.0, 65.0, 44.0],
    [-148.0, 178.0, 420.0, 98.0, 47.0],
    [220.0, 181.0, 462.0, 83.0, 48.0],
    [312.0, 184.0, 510.0, 64.0, 38.0],
    [-470.0, 230.0, 970.0, 146.0, 60.0],
    [460.0, 249.0, 1_330.0, 184.0, 83.0],
];

pub(super) fn draw(
    vertices: &mut Vec<Vertex>,
    camera: Camera,
    view: Mat4,
    eye: Vec3,
    aircraft: Vec3,
    aspect: f32,
    step: u64,
) {
    sky(vertices, camera, view, eye, aspect);
    let world = World { view, eye };
    water(vertices, &world, aircraft, step);

    for (index, island) in ISLANDS.iter().enumerate() {
        let [x, z] = island.center;
        let coverage = if index == 0 {
            1.0
        } else {
            scenery_coverage(Vec2::new(aircraft.x - x, aircraft.z - z).length())
        };
        if coverage == 0.0 {
            continue;
        }

        let [radius_x, radius_z] = island.radius;
        let first_tile = ISLAND_START + index as u32 * ISLAND_LAYERS;
        world.draw(
            vertices,
            horizontal(x, SEA_LEVEL + 0.15, z, radius_x * 1.2, radius_z * 1.2),
            first_tile,
            coverage,
        );
        let segments = 32;
        let rim = |segment| {
            let angle = segment as f32 * std::f32::consts::TAU / segments as f32;
            let radial = Vec2::from_angle(angle);
            let (edge, _) = coast(index, angle);
            Vec3::new(
                x + radial.x * radius_x * edge,
                SEA_LEVEL,
                z - radial.y * radius_z * edge,
            )
        };
        let rise = Vec3::Y * (island.height - SEA_LEVEL);
        for segment in 0..segments {
            let left = rim(segment);
            let right = rim(segment + 1);
            world.draw(
                vertices,
                [left + rise, right + rise, right, left],
                first_tile + 1,
                coverage,
            );
        }
        world.draw(
            vertices,
            horizontal(x, island.height, z, radius_x, radius_z),
            first_tile + 2,
            coverage,
        );
    }

    let [x, z] = ISLAND_CENTER;
    for [dx, dz, size] in PALMS {
        for layer in 0..PALM_LAYERS {
            let crown_width = size * 1.32;
            let y = ISLAND_HEIGHT + 0.15 + layer as f32 * size * 0.38;
            world.draw(
                vertices,
                horizontal(x + dx, y, z + dz, crown_width, crown_width),
                PALM_START + layer,
                1.0,
            );
        }
    }

    for [x, y, z, width, depth] in CLOUDS {
        for layer in 0..CLOUD_LAYERS {
            let height = y + layer as f32 * width * 0.075;
            world.draw(
                vertices,
                horizontal(x, height, z, width, depth),
                CLOUD_START + layer,
                1.0,
            );
        }
    }
}

struct World {
    view: Mat4,
    eye: Vec3,
}

impl World {
    fn draw(&self, vertices: &mut Vec<Vertex>, corners: [Vec3; 4], tile: u32, coverage: f32) {
        let effects = corners.map(|corner| [fog(corner.distance(self.eye)), coverage]);
        quad_with_environment(vertices, self.view, corners, tile, effects);
    }
}

fn fog(distance: f32) -> f32 {
    smooth_unit((distance - FOG_NEAR) / (FOG_FAR - FOG_NEAR))
}

fn scenery_coverage(distance: f32) -> f32 {
    smooth_unit((distance - BACKDROP_HIDDEN) / (BACKDROP_VISIBLE - BACKDROP_HIDDEN))
}

fn smooth_unit(value: f32) -> f32 {
    let t = value.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn sky(vertices: &mut Vec<Vertex>, camera: Camera, view: Mat4, eye: Vec3, aspect: f32) {
    if matches!(camera, Camera::Overhead) {
        sky_band(vertices, aspect, Vec2::Y, -4.0, 4.0, 0);
        return;
    }

    // At a fixed clip depth the world-ray Y component is affine in screen XY.
    // Work in aspect-scaled coordinates so rolling the camera also rolls the bands.
    let inverse = view.inverse();
    let ray_height = |x, y| {
        let far = inverse * Vec4::new(x, y, 1.0, 1.0);
        (far.y - eye.y * far.w) / far.w
    };
    let center = ray_height(0.0, 0.0);
    let up = Vec2::new(
        (ray_height(1.0, 0.0) - center) / aspect,
        ray_height(0.0, 1.0) - center,
    );
    let vertical = up.length();
    if vertical < 0.001 {
        let tile = if center.is_sign_positive() {
            SKY_COLORS.len() as u32 - 1
        } else {
            0
        };
        sky_band(vertices, aspect, Vec2::Y, -4.0, 4.0, tile);
        return;
    }

    let normal = up / vertical;
    let limit = Vec2::new(aspect, 1.0).length() + 0.01;
    let horizon = -center / vertical;
    let edges = [
        -limit,
        horizon,
        horizon + 0.09,
        horizon + 0.22,
        horizon + 0.40,
        horizon + 0.66,
        horizon + 0.99,
        limit,
    ];
    for (index, heights) in edges.windows(2).enumerate() {
        let bottom = heights[0].max(-limit);
        let top = heights[1].min(limit);
        if bottom < top {
            sky_band(vertices, aspect, normal, bottom, top, index as u32);
        }
    }
}

fn sky_band(
    vertices: &mut Vec<Vertex>,
    aspect: f32,
    normal: Vec2,
    bottom: f32,
    top: f32,
    tile: u32,
) {
    let tangent = Vec2::new(normal.y, -normal.x) * (aspect.hypot(1.0) + 0.01);
    let corners = [
        top * normal - tangent,
        top * normal + tangent,
        bottom * normal + tangent,
        bottom * normal - tangent,
    ]
    .map(|p| Vec3::new(p.x / aspect, p.y, 1.0));
    quad_with_environment(
        vertices,
        Mat4::IDENTITY,
        corners,
        SKY_START + tile,
        [[0.0, 1.0]; 4],
    );
}

fn water(vertices: &mut Vec<Vertex>, world: &World, aircraft: Vec3, step: u64) {
    let column = (aircraft.x / WATER_CELL).floor() as i32;
    let row = (aircraft.z / WATER_CELL).floor() as i32;
    let span = 19;
    for z in row - span..=row + span {
        for x in column - span..=column + span {
            let tile = water_tile(x, z, step);
            world.draw(
                vertices,
                horizontal(
                    (x as f32 + 0.5) * WATER_CELL,
                    SEA_LEVEL,
                    (z as f32 + 0.5) * WATER_CELL,
                    WATER_CELL * 0.5,
                    WATER_CELL * 0.5,
                ),
                tile,
                1.0,
            );
        }
    }
}

fn hash(x: i32, y: i32, seed: u32) -> u32 {
    let mut value =
        (x as u32).wrapping_mul(0x9e37_79b9) ^ (y as u32).wrapping_mul(0x85eb_ca6b) ^ seed;
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb_352d);
    value ^ (value >> 15)
}

fn water_tile(x: i32, z: i32, step: u64) -> u32 {
    let phase = u64::from(hash(x, z, 17) % 112);
    let variant = hash(x, z, 73) % WATER_VARIANTS;
    let start = if (step % 112 + phase) % 112 < 9 {
        GLINT_START
    } else {
        WATER_START
    };
    start + variant
}

pub(super) fn pixel(tile: u32, x: i32, y: i32) -> [u8; 4] {
    match tile {
        SOURCE_START..WATER_START => source_pixel((tile - SOURCE_START) as usize, x / 2, y / 2),
        WATER_START..GLINT_START => water_pixel(tile - WATER_START, x, y, false),
        GLINT_START..ISLAND_START => water_pixel(tile - GLINT_START, x, y, true),
        ISLAND_START..PALM_START => {
            let island = (tile - ISLAND_START) / ISLAND_LAYERS;
            let layer = (tile - ISLAND_START) % ISLAND_LAYERS;
            island_pixel(island as usize, layer, x, y)
        }
        PALM_START..CLOUD_START => palm_pixel(tile - PALM_START, x / 2, y / 2),
        CLOUD_START..SKY_START => cloud_pixel(tile - CLOUD_START, x, y),
        SKY_START..ATLAS_END => {
            let [r, g, b] = SKY_COLORS[(tile - SKY_START) as usize];
            [r, g, b, 255]
        }
        _ => unreachable!(),
    }
}

fn source_pixel(tile: usize, x: i32, y: i32) -> [u8; 4] {
    let column = tile * SOURCE_SIZE + x.rem_euclid(SOURCE_SIZE as i32) as usize;
    let row = y.rem_euclid(SOURCE_SIZE as i32) as usize;
    let offset = (row * SOURCE_SIZE * SOURCE_COUNT + column) * 4;
    SOURCE_RGBA[offset..offset + 4].try_into().unwrap()
}

fn water_pixel(variant: u32, x: i32, y: i32, glint: bool) -> [u8; 4] {
    let [r, g, b, a] = source_pixel(DEEP, 0, 0);
    let mut color = [r, g, b, a];
    for line in 0..9 {
        let pattern = hash(line, 0, variant + 1);
        let row = ((pattern >> 8) % 28 + 2) as i32;
        let start = ((pattern >> 16) % 26 + 2) as i32;
        let width = (pattern % 4 + 1) as i32;
        if y == row && (start..start + width).contains(&x) {
            let [_, light_g, light_b, _] = source_pixel(DEEP, 0, 3);
            color = [r + 5, g + (light_g - g) / 2, b + (light_b - b) / 2, a];
            if glint && line == 2 {
                return [60, 137, 169, 255];
            }
        }
    }
    color
}

fn coast(index: usize, angle: f32) -> (f32, f32) {
    let phase = ISLANDS[index].seed as f32;
    let detail = (angle * 5.0 + phase).sin() * 0.10 + (angle * 3.0 - phase).sin() * 0.08;
    // The solid main island matches the collision cylinder. The shallows and material
    // boundary carry the irregular contour there; the other islands can vary radially.
    let land_edge = if index == 0 { 1.0 } else { 0.80 + detail };
    (land_edge, detail)
}

fn island_pixel(index: usize, layer: u32, x: i32, y: i32) -> [u8; 4] {
    let position =
        (Vec2::new(x as f32, y as f32) + Vec2::splat(0.5)) * (2.0 / TILE as f32) - Vec2::ONE;
    let (land_edge, detail) = coast(index, position.y.atan2(position.x));
    let noise = hash(x, y, ISLANDS[index].seed);
    let variation = (noise % 9) as u8;
    let radius = position.length();
    if layer == 0 {
        let radius = radius * 1.2;
        let shore_edge = land_edge + 0.11 + detail * 0.36;
        if radius > shore_edge + 0.08 {
            return [0; 4];
        }
        let (sx, sy) = (x + noise as i32 % 2, y);
        if radius > shore_edge - 0.02 {
            return source_pixel(WATER, sx, sy);
        }
        if radius > land_edge - 0.025 {
            let foam = source_pixel(FOAM, sx, sy);
            if noise % 11 <= 1 && radius > land_edge + 0.035 {
                return source_pixel(FOAM, sx, 3);
            }
            return foam;
        }
        return source_pixel(SAND, x, y);
    }

    if layer == 1 {
        // These texels cover vertical faces, so the horizontal shoreline mask
        // must not cut holes in the rock wall.
        let [r, g, b, _] = source_pixel(ROCK, x + y / 4, y / 2);
        let strata = [1, 7, 4, 13][(y / 8) as usize];
        let shade = strata + variation / 3;
        return [
            (r / 2 + 32) - shade,
            (g / 2 + 34) - shade,
            (b / 2 + 34) - shade,
            255,
        ];
    }
    if radius > land_edge {
        return [0; 4];
    }

    let sand_start = land_edge - 0.18 + detail * 0.56;
    let rock_zone = (position - Vec2::new(0.42, -0.32)).length() < 0.28 + detail * 0.46;
    if radius > sand_start {
        return source_pixel(SAND, x, y);
    }
    if rock_zone {
        return source_pixel(ROCK, x, y);
    }
    let [r, g, b, a] = source_pixel(GRASS, x, y);
    [r + variation / 2, g + variation, b + variation / 2, a]
}

fn palm_pixel(layer: u32, x: i32, y: i32) -> [u8; 4] {
    let dx = x - 8 + (layer == 0) as i32;
    let dy = y - 8;
    // Stem bends across the lower slices. Crown uses five outlined fronds.
    if layer < 2 {
        return if dx * dx + dy * dy <= 4 {
            source_pixel(PALM_SIDE, 7, 7)
        } else {
            [0; 4]
        };
    }
    let point = Vec2::new(dx as f32, dy as f32);
    let radius = point.length();
    let angle = point.y.atan2(point.x);
    let spread = 7.3 - (layer as f32 - 2.0) * 1.30;
    let edge = spread * (0.72 + 0.28 * (angle * 5.0).cos());
    if radius > edge {
        return [0; 4];
    }
    if layer == 2 || radius > edge - 1.15 {
        return source_pixel(PALM_SIDE, 6, 1);
    }
    match layer {
        3 => source_pixel(PALM_SIDE, 7, 3),
        _ => [109, 166, 68, 255],
    }
}

fn cloud_pixel(layer: u32, x: i32, y: i32) -> [u8; 4] {
    let p = Vec2::new(x as f32, y as f32);
    let lobes = [
        (Vec2::new(8.0, 17.0), 6.0),
        (Vec2::new(16.0, 13.0), 8.5),
        (Vec2::new(23.0, 18.0), 7.0),
        (Vec2::new(15.0, 21.0), 6.5),
    ];
    let edge = lobes
        .iter()
        .map(|(center, radius)| p.distance(*center) - radius)
        .fold(f32::INFINITY, f32::min)
        + layer as f32 * 1.4;
    if edge > 0.0 {
        return [0; 4];
    }

    match layer {
        0 => [115, 152, 173, 255],
        1 => [161, 193, 209, 255],
        2 => [204, 224, 230, 255],
        _ => [244, 245, 230, 255],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_tiles_preserve_palette_pixellated_scaling_and_alpha() {
        for (tile, expected) in [
            (DEEP, [10, 58, 92, 255]),
            (WATER, [22, 99, 155, 255]),
            (FOAM, [59, 166, 217, 255]),
            (SAND, [228, 201, 147, 255]),
            (GRASS, [58, 115, 41, 255]),
            (ROCK, [92, 104, 115, 255]),
            (PALM_SIDE, [0; 4]),
        ] {
            assert_eq!(pixel(SOURCE_START + tile as u32, 0, 0), expected);
            assert_eq!(pixel(SOURCE_START + tile as u32, 1, 1), expected);
        }
        assert_eq!(source_pixel(ROCK, 3, 8), [92, 104, 115, 255]);
        assert_eq!(source_pixel(PALM_SIDE, 7, 7), [138, 90, 50, 255]);
        assert_eq!(source_pixel(PALM_SIDE, 6, 1), [44, 103, 44, 255]);
    }

    #[test]
    fn primary_island_mask_matches_collision_at_texel_centers() {
        for y in 0..TILE as i32 {
            for x in 0..TILE as i32 {
                let world_distance =
                    (x as f32 - 15.5).hypot(y as f32 - 15.5) * ISLAND_RADIUS / 16.0;
                assert_eq!(
                    island_pixel(0, 2, x, y)[3] == 255,
                    world_distance <= ISLAND_RADIUS
                );
            }
        }
        assert_eq!(ISLANDS[0].height, ISLAND_HEIGHT);
        assert_eq!(ISLANDS[0].center, ISLAND_CENTER);
    }

    #[test]
    fn cliff_faces_stay_opaque_outside_the_top_surface_mask() {
        for island in 0..ISLANDS.len() {
            for y in 0..TILE as i32 {
                for x in 0..TILE as i32 {
                    assert_eq!(island_pixel(island, 1, x, y)[3], 255);
                }
            }
            assert_eq!(island_pixel(island, 2, 0, 0)[3], 0);
            assert_ne!(
                island_pixel(island, 1, 0, 0),
                island_pixel(island, 1, 0, 31)
            );
        }
    }

    #[test]
    fn scenery_masks_and_visibility_are_distinct() {
        assert!((scenery_coverage(305.0) - 0.5).abs() < f32::EPSILON);
        assert_eq!(scenery_coverage(BACKDROP_HIDDEN), 0.0);
        assert_eq!(scenery_coverage(BACKDROP_VISIBLE), 1.0);
        assert_eq!(fog(FOG_NEAR), 0.0);
        assert_eq!(fog(FOG_FAR), 1.0);
        assert!(
            (0..32).any(
                |y| (0..32).any(|x| island_pixel(1, 2, x, y)[3] != island_pixel(2, 2, x, y)[3])
            )
        );
    }

    #[test]
    fn water_glints_are_short_and_anchored_to_the_cell() {
        let glint_count = (0..112)
            .filter(|&step| water_tile(74, -12, step) >= GLINT_START)
            .count();
        assert_eq!(glint_count, 9);
        assert!((0..112).all(|step| water_tile(74, -12, step) == water_tile(74, -12, step + 112)));
        assert!((0..112).any(|step| water_tile(74, -12, step) != water_tile(75, -12, step)));
    }

    #[test]
    fn layered_sprites_have_transparent_edges_and_distinct_layers() {
        assert_eq!(palm_pixel(0, 0, 0), [0; 4]);
        assert_eq!(palm_pixel(1, 8, 8), [138, 90, 50, 255]);
        assert_eq!(palm_pixel(4, 8, 8), [109, 166, 68, 255]);
        assert_eq!(palm_pixel(3, 14, 8), [44, 103, 44, 255]);
        assert_eq!(palm_pixel(3, 15, 8), [0; 4]);
        for layer in 0..CLOUD_LAYERS {
            assert_eq!(cloud_pixel(layer, 0, 0), [0; 4]);
            assert_eq!(cloud_pixel(layer, 16, 13)[3], 255);
        }
        assert_ne!(cloud_pixel(0, 16, 13), cloud_pixel(3, 16, 13));
    }
}
