use std::collections::{HashSet, VecDeque};

use flight_core::{FIXED_DT, FlightCommand, FlightInput};
use winit::keyboard::KeyCode;

#[derive(Default)]
pub struct Input {
    keys: HashSet<KeyCode>,
    commands: VecDeque<FlightCommand>,
    mouse: [f32; 2],
    mouse_flight: bool,
}

impl Input {
    pub fn key(&mut self, key: KeyCode, pressed: bool) -> bool {
        if pressed {
            let started = self.keys.insert(key);
            if started && key == KeyCode::KeyR {
                self.commands.push_back(FlightCommand::Reset);
            }
            started
        } else {
            self.keys.remove(&key);
            false
        }
    }

    pub fn mouse_button(&mut self, pressed: bool) {
        self.mouse_flight = pressed;
        self.mouse = [0.0; 2];
    }

    pub fn mouse_motion(&mut self, delta: (f64, f64)) {
        if self.mouse_flight {
            self.mouse[0] = (self.mouse[0] + delta.0 as f32 * 0.035).clamp(-1.0, 1.0);
            self.mouse[1] = (self.mouse[1] - delta.1 as f32 * 0.035).clamp(-1.0, 1.0);
        }
    }

    fn axis(&self, positive: &[KeyCode], negative: &[KeyCode]) -> f32 {
        let pressed = |keys: &[KeyCode]| keys.iter().any(|key| self.keys.contains(key));
        f32::from(pressed(positive)) - f32::from(pressed(negative))
    }

    fn next_step(&mut self) -> FlightInput {
        use KeyCode::*;
        let [mouse_yaw, mouse_pitch] = std::mem::take(&mut self.mouse);
        // Touch adapters can supply normalized axes at this same snapshot boundary.
        FlightInput {
            roll: self.axis(&[KeyD, ArrowRight], &[KeyA, ArrowLeft]),
            pitch: (self.axis(&[KeyW, ArrowUp], &[KeyS, ArrowDown]) + mouse_pitch).clamp(-1.0, 1.0),
            yaw: (self.axis(&[KeyE], &[KeyQ]) + mouse_yaw).clamp(-1.0, 1.0),
            throttle_delta: self.axis(&[KeyX], &[KeyZ]),
            command: self.commands.pop_front(),
        }
    }
}

#[derive(Default)]
pub struct FixedFrame {
    pub input: Input,
    accumulated: f64,
}

impl FixedFrame {
    pub fn advance(&mut self, elapsed: f64, mut step: impl FnMut(FlightInput)) {
        let dt = f64::from(FIXED_DT);
        self.accumulated += elapsed.min(dt * 5.0);
        while self.accumulated >= dt {
            step(self.input.next_step());
            self.accumulated -= dt;
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_survives_zero_steps_and_is_consumed_once_on_catch_up() {
        let dt = f64::from(FIXED_DT);
        let mut frame = FixedFrame::default();
        frame.input.key(KeyCode::KeyR, true);
        frame.input.key(KeyCode::KeyR, true);
        frame.advance(dt * 0.5, |_| panic!("zero-step frame"));
        let mut observed = Vec::new();
        frame.advance(dt * 2.5, |input| observed.push(input.command));
        assert_eq!(observed.len(), 3);
        assert!(matches!(observed[0], Some(FlightCommand::Reset)));
        assert!(observed[1..].iter().all(Option::is_none));
    }

    #[test]
    fn focus_loss_discards_time_keys_mouse_and_commands() {
        let dt = f64::from(FIXED_DT);
        let mut frame = FixedFrame::default();
        frame.input.key(KeyCode::KeyW, true);
        frame.input.key(KeyCode::ArrowLeft, true);
        frame.input.key(KeyCode::KeyX, true);
        frame.input.key(KeyCode::KeyR, true);
        frame.input.mouse_button(true);
        frame.input.mouse_motion((20.0, -20.0));
        frame.advance(dt * 0.5, |_| panic!("zero-step frame"));
        frame.clear();
        frame.advance(dt * 0.5, |_| panic!("old frame time survived"));
        frame.advance(dt * 0.5, |input| {
            assert_eq!(
                [input.throttle_delta, input.yaw, input.pitch, input.roll],
                [0.0; 4]
            );
            assert!(input.command.is_none());
        });
    }

    #[test]
    fn roll_aliases_share_one_axis() {
        use KeyCode::*;

        let mut input = Input::default();
        input.key(KeyA, true);
        input.key(ArrowLeft, true);
        assert_eq!(input.next_step().roll, -1.0);

        input.key(KeyA, false);
        assert_eq!(input.next_step().roll, -1.0);
        input.key(KeyD, true);
        assert_eq!(input.next_step().roll, 0.0);
        input.key(ArrowLeft, false);
        assert_eq!(input.next_step().roll, 1.0);
        input.key(KeyD, false);

        input.key(ArrowRight, true);
        assert_eq!(input.next_step().roll, 1.0);
    }

    #[test]
    fn pitch_aliases_and_throttle_can_be_used_independently() {
        use KeyCode::*;

        let mut input = Input::default();
        input.key(KeyW, true);
        input.key(ArrowUp, true);
        input.key(KeyZ, true);
        let step = input.next_step();
        assert_eq!([step.pitch, step.throttle_delta], [1.0, -1.0]);

        input.key(KeyW, false);
        assert_eq!(input.next_step().pitch, 1.0);
        input.key(KeyS, true);
        input.key(KeyX, true);
        let step = input.next_step();
        assert_eq!([step.pitch, step.throttle_delta], [0.0, 0.0]);

        input.key(ArrowUp, false);
        input.key(KeyZ, false);
        let step = input.next_step();
        assert_eq!([step.pitch, step.throttle_delta], [-1.0, 1.0]);

        input.key(KeyS, false);
        input.key(ArrowDown, true);
        assert_eq!(input.next_step().pitch, -1.0);
    }

    #[test]
    fn opposite_keys_cancel_and_mouse_delta_is_used_once() {
        let mut input = Input::default();
        input.key(KeyCode::KeyA, true);
        input.key(KeyCode::KeyD, true);
        input.mouse_button(true);
        input.mouse_motion((100.0, -100.0));
        let first = input.next_step();
        assert_eq!([first.roll, first.yaw, first.pitch], [0.0, 1.0, 1.0]);
        let second = input.next_step();
        assert_eq!([second.roll, second.yaw, second.pitch], [0.0; 3]);
    }
}
