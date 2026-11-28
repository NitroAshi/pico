use super::*;

#[test]
fn neutral_input_flies_straight_at_spawn_speed() {
    let mut simulation = Simulation::new();
    let spawn = *simulation.state();
    for _ in 0..60 {
        assert_eq!(simulation.step(FlightInput::default()), None);
    }
    let state = simulation.state();
    assert_eq!(&state.position[..2], &spawn.position[..2]);
    assert!((state.position[2] - spawn.speed).abs() < 0.001);
    assert_eq!((state.pitch, state.roll, state.yaw), (0.0, 0.0, 0.0));
    assert_eq!(state.throttle, spawn.throttle);
}

#[test]
fn opposing_intents_cancel_in_one_snapshot() {
    let opposing_buttons = f32::from(true) - f32::from(true);
    let input = FlightInput {
        roll: opposing_buttons,
        pitch: opposing_buttons,
        yaw: opposing_buttons,
        throttle_delta: opposing_buttons,
        command: None,
    };
    let mut simulation = Simulation::new();
    let mut neutral = simulation.clone();
    simulation.step(input);
    neutral.step(FlightInput::default());
    assert_eq!(simulation.state(), neutral.state());
}

#[test]
fn arcade_controls_turn_climb_dive_and_roll() {
    let mut simulation = Simulation::new();
    simulation.step(FlightInput {
        roll: 1.0,
        pitch: 1.0,
        yaw: 1.0,
        ..FlightInput::default()
    });
    let state = *simulation.state();
    assert!(state.position[0] > 0.0);
    assert!(state.position[1] > SPAWN_POSITION[1]);
    assert!(state.roll > 0.0);
    assert!(state.yaw > 0.0);

    simulation.step(FlightInput {
        pitch: -1.0,
        ..FlightInput::default()
    });
    simulation.step(FlightInput {
        pitch: -1.0,
        ..FlightInput::default()
    });
    assert!(simulation.state().pitch < 0.0);
}

#[test]
fn axes_and_throttle_are_bounded() {
    let mut simulation = Simulation::new();
    let mut normalized = simulation.clone();
    for _ in 0..180 {
        simulation.step(FlightInput {
            roll: 100.0,
            pitch: 100.0,
            yaw: 100.0,
            throttle_delta: 100.0,
            command: None,
        });
        normalized.step(FlightInput {
            roll: 1.0,
            pitch: 1.0,
            yaw: 1.0,
            throttle_delta: 1.0,
            command: None,
        });
    }
    let state = simulation.state();
    assert_eq!(state, normalized.state());
    assert_eq!(state.pitch, PITCH_LIMIT);
    assert_eq!(state.throttle, 1.0);
    assert!((MIN_SPEED..=MAX_SPEED).contains(&state.speed));
    assert!((-PI..PI).contains(&state.roll));
    assert!((-PI..PI).contains(&state.yaw));
    for _ in 0..180 {
        simulation.step(FlightInput {
            throttle_delta: -1.0,
            ..FlightInput::default()
        });
    }
    assert_eq!(simulation.state().throttle, 0.0);
    assert!((MIN_SPEED..=MAX_SPEED).contains(&simulation.state().speed));
}

#[test]
fn non_finite_axes_are_neutral() {
    let mut simulation = Simulation::new();
    let mut neutral = simulation.clone();
    simulation.step(FlightInput {
        roll: f32::NAN,
        pitch: f32::INFINITY,
        yaw: f32::NEG_INFINITY,
        throttle_delta: f32::NAN,
        command: None,
    });
    neutral.step(FlightInput::default());
    assert_eq!(simulation.state(), neutral.state());
}

#[test]
fn island_collision_fires_once_and_reset_restores_spawn() {
    let mut simulation = Simulation::new();
    simulation.state.position = [0.0, ISLAND_HEIGHT - 1.0, ISLAND_CENTER[1] - ISLAND_RADIUS - 0.5];
    assert_eq!(simulation.step(FlightInput::default()), Some(CollisionEvent::Island));
    let crashed = *simulation.state();
    assert!((crashed.position[2] - (ISLAND_CENTER[1] - ISLAND_RADIUS)).abs() < 0.001);
    assert!(crashed.crashed);
    assert_eq!(simulation.step(FlightInput::default()), None);
    assert_eq!(*simulation.state(), crashed);

    assert_eq!(
        simulation.step(FlightInput {
            pitch: 1.0,
            command: Some(FlightCommand::Reset),
            ..FlightInput::default()
        }),
        None
    );
    assert_eq!(simulation.state(), Simulation::new().state());
}

#[test]
fn island_contact_respects_height_and_precedes_the_sea() {
    assert_eq!(
        first_contact([0.0, 35.0, 420.0], [0.0, -22.0, 0.0]),
        Some((0.5, CollisionEvent::Island))
    );
    assert_eq!(
        first_contact([0.0, 25.0, 299.0], [0.0, 0.0, 3.0]),
        None
    );
    assert_eq!(
        first_contact([0.0, 0.25, 299.0], [0.0, -1.0, 2.0]),
        Some((0.25, CollisionEvent::Sea))
    );
}

#[test]
fn dive_into_water_emits_sea_collision() {
    let mut simulation = Simulation::new();
    let input = FlightInput {
        pitch: -1.0,
        ..FlightInput::default()
    };
    let event = (0..300).find_map(|_| simulation.step(input));
    assert_eq!(event, Some(CollisionEvent::Sea));
    assert!((simulation.state().position[1] - SEA_LEVEL).abs() < 0.001);
}

#[test]
fn fixed_step_replay_is_independent_of_frame_grouping() {
    let inputs: Vec<_> = (0..120)
        .map(|step| FlightInput {
            pitch: if step < 50 { 0.2 } else { -0.1 },
            yaw: 0.3,
            roll: 0.05,
            throttle_delta: 0.4,
            command: (step == 60).then_some(FlightCommand::Reset),
        })
        .collect();
    let mut single_step_frames = Simulation::new();
    let mut multi_step_frames = Simulation::new();

    for input in &inputs {
        single_step_frames.step(*input);
    }
    for frame in inputs.chunks(3) {
        for input in frame {
            multi_step_frames.step(*input);
        }
    }
    assert_eq!(single_step_frames.state(), multi_step_frames.state());
}
