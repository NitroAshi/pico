//! Fixed-step arcade flight simulation with no platform or rendering dependencies.

use std::f32::consts::{FRAC_PI_3, PI, TAU};

/// Seconds per simulation step. The application owns frame timing.
pub const FIXED_DT: f32 = 1.0 / 60.0;
pub const SEA_LEVEL: f32 = 0.0;
/// Island center in the horizontal X/Z plane.
pub const ISLAND_CENTER: [f32; 2] = [0.0, 420.0];
pub const ISLAND_RADIUS: f32 = 120.0;
pub const ISLAND_HEIGHT: f32 = 24.0;

const SPAWN_POSITION: [f32; 3] = [0.0, 85.0, 0.0];
const PITCH_LIMIT: f32 = FRAC_PI_3;
const MIN_SPEED: f32 = 24.0;
const MAX_SPEED: f32 = 108.0;
const THROTTLE_RATE: f32 = 0.7;
const START_THROTTLE: f32 = 0.45;

/// Complete input snapshot for one step. Axes are normalized to -1 through 1.
/// Zero is neutral. Opposing buttons on an axis should cancel before sampling.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FlightInput {
    pub roll: f32,
    pub pitch: f32,
    pub yaw: f32,
    pub throttle_delta: f32,
    /// The application should submit a one-shot command on one step only.
    pub command: Option<FlightCommand>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlightCommand {
    /// Restore the spawn state without advancing flight on this step.
    Reset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollisionEvent {
    Island,
    Sea,
}

/// Position is X right, Y up, Z forward. Angles are radians.
/// Positive yaw turns toward +X, positive pitch climbs, and positive roll banks right.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlightState {
    pub position: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub speed: f32,
    pub throttle: f32,
    pub crashed: bool,
}

#[derive(Debug, Clone)]
pub struct Simulation {
    state: FlightState,
}

impl Default for Simulation {
    fn default() -> Self {
        Self::new()
    }
}

impl Simulation {
    pub fn new() -> Self {
        Self {
            state: FlightState {
                position: SPAWN_POSITION,
                yaw: 0.0,
                pitch: 0.0,
                roll: 0.0,
                speed: target_speed(START_THROTTLE),
                throttle: START_THROTTLE,
                crashed: false,
            },
        }
    }

    pub fn state(&self) -> &FlightState {
        &self.state
    }

    /// Advance by one fixed step and report the first contact, if any.
    /// After a crash the aircraft stays at the contact point until reset.
    pub fn step(&mut self, input: FlightInput) -> Option<CollisionEvent> {
        if input.command == Some(FlightCommand::Reset) {
            *self = Self::new();
            return None;
        }

        let state = &mut self.state;
        if state.crashed {
            return None;
        }

        state.throttle =
            (state.throttle + axis(input.throttle_delta) * THROTTLE_RATE * FIXED_DT).clamp(0.0, 1.0);
        state.speed += (target_speed(state.throttle) - state.speed) * (2.0 * FIXED_DT);
        state.pitch =
            (state.pitch + axis(input.pitch) * 1.35 * FIXED_DT).clamp(-PITCH_LIMIT, PITCH_LIMIT);
        state.roll = wrap_angle(state.roll + axis(input.roll) * 2.8 * FIXED_DT);
        state.yaw = wrap_angle(
            state.yaw + (axis(input.yaw) * 1.25 + state.roll.sin() * 0.85) * FIXED_DT,
        );

        let (sin_pitch, cos_pitch) = state.pitch.sin_cos();
        let (sin_yaw, cos_yaw) = state.yaw.sin_cos();
        let distance = state.speed * FIXED_DT;
        let movement = [
            sin_yaw * cos_pitch * distance,
            sin_pitch * distance,
            cos_yaw * cos_pitch * distance,
        ];
        let collision = first_contact(state.position, movement);
        let fraction = collision.map_or(1.0, |(fraction, _)| fraction);
        for (position, step) in state.position.iter_mut().zip(movement) {
            *position += step * fraction;
        }
        state.crashed = collision.is_some();
        collision.map(|(_, event)| event)
    }
}

fn axis(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(-1.0, 1.0)
    } else {
        0.0
    }
}

fn wrap_angle(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

fn target_speed(throttle: f32) -> f32 {
    MIN_SPEED + (MAX_SPEED - MIN_SPEED) * throttle
}

fn first_contact(position: [f32; 3], movement: [f32; 3]) -> Option<(f32, CollisionEvent)> {
    let sea = crossing_fraction(position[1], movement[1], SEA_LEVEL);
    if let Some(island) = island_entry(position, movement)
        .filter(|&island| sea.is_none_or(|sea| island <= sea))
    {
        return Some((island, CollisionEvent::Island));
    }
    sea.map(|fraction| (fraction, CollisionEvent::Sea))
}

fn crossing_fraction(y: f32, delta: f32, level: f32) -> Option<f32> {
    if y <= level {
        Some(0.0)
    } else if delta < 0.0 && y + delta <= level {
        Some((level - y) / delta)
    } else {
        None
    }
}

/// Intersect the step with the island's horizontal circle, then clip to its top.
/// Sea contact separately limits the bottom of the cylinder.
fn island_entry([x, y, z]: [f32; 3], [dx, dy, dz]: [f32; 3]) -> Option<f32> {
    let x = x - ISLAND_CENTER[0];
    let z = z - ISLAND_CENTER[1];
    let offset = x * x + z * z - ISLAND_RADIUS * ISLAND_RADIUS;
    let travel = dx * dx + dz * dz;
    let (enter, exit) = if travel == 0.0 {
        if offset > 0.0 {
            return None;
        }
        (0.0, 1.0)
    } else {
        let projection = x * dx + z * dz;
        let discriminant = projection * projection - travel * offset;
        if discriminant < 0.0 {
            return None;
        }
        let span = discriminant.sqrt();
        (
            ((-projection - span) / travel).max(0.0),
            ((-projection + span) / travel).min(1.0),
        )
    };

    let entry = enter.max(crossing_fraction(y, dy, ISLAND_HEIGHT)?);
    let exit = if dy > 0.0 {
        exit.min((ISLAND_HEIGHT - y) / dy)
    } else {
        exit
    };
    (entry <= exit).then_some(entry)
}

#[cfg(test)]
mod tests;
