mod aircraft;
mod environment;
mod hud;
mod input;
mod renderer;
mod scene;

use std::{error::Error, sync::Arc, time::Instant};

use aircraft::FlightEffects;
use flight_core::{FlightCommand, Simulation};
use input::FixedFrame;
use renderer::Renderer;
use scene::Camera;
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{DeviceEvent, DeviceId, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

#[derive(Default)]
struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    simulation: Simulation,
    effects: FlightEffects,
    frame: FixedFrame,
    last_frame: Option<Instant>,
    focused: bool,
    camera: Camera,
    crash_label: &'static str,
    error: Option<Box<dyn Error>>,
}

impl App {
    fn stop_with_error(&mut self, events: &ActiveEventLoop, error: Box<dyn Error>) {
        self.error = Some(error);
        events.exit();
    }

    fn update_title(&self, window: &Window) {
        window.set_title(&format!(
            "Island Flight | {}{} | 1/2/3 View · WASD / Arrows · QE Yaw · ZX Throttle · Hold RMB · R Reset",
            self.camera.label(),
            self.crash_label,
        ));
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.renderer.is_some() {
            return;
        }

        let window = match events.create_window(
            Window::default_attributes()
                .with_title("Island Flight")
                .with_inner_size(LogicalSize::new(1080, 680))
                .with_visible(false),
        ) {
            Ok(window) => Arc::new(window),
            Err(error) => return self.stop_with_error(events, error.into()),
        };

        match pollster::block_on(Renderer::new(window.clone())) {
            Ok(renderer) => self.renderer = Some(renderer),
            Err(error) => return self.stop_with_error(events, error),
        }

        self.update_title(&window);
        window.set_visible(true);
        window.request_redraw();
        self.window = Some(window);
    }

    fn suspended(&mut self, _: &ActiveEventLoop) {
        self.renderer = None;
        self.window = None;
        self.frame.clear();
        self.last_frame = None;
        self.focused = false;
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if self.focused
            && let DeviceEvent::MouseMotion { delta } = event
        {
            self.frame.input.mouse_motion(delta);
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(window) = self.window.clone().filter(|window| window.id() == id) else {
            return;
        };

        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                self.frame.clear();
                self.last_frame = None;
                window.request_redraw();
            }
            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size);
                }
                self.last_frame = None;
                window.request_redraw();
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if self.focused => {
                if let PhysicalKey::Code(key) = event.physical_key
                    && !event.repeat
                    && self.frame.input.key(key, event.state.is_pressed())
                {
                    self.camera = match key {
                        KeyCode::Digit1 => Camera::Overhead,
                        KeyCode::Digit2 => Camera::Chase,
                        KeyCode::Digit3 => Camera::Cockpit,
                        KeyCode::Escape => return events.exit(),
                        _ => self.camera,
                    };
                    self.update_title(&window);
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Right,
                ..
            } if self.focused => {
                self.frame.input.mouse_button(state.is_pressed());
            }
            WindowEvent::RedrawRequested => {
                if self.focused && window.inner_size().width > 0 && window.inner_size().height > 0 {
                    let now = Instant::now();
                    if let Some(last) = self.last_frame.replace(now) {
                        self.frame
                            .advance(now.duration_since(last).as_secs_f64(), |input| {
                                self.simulation.step(input);
                                self.effects.advance(
                                    self.simulation.state(),
                                    input.command == Some(FlightCommand::Reset),
                                );
                            });
                    }
                }
                let crash_label = if self.simulation.state().crashed {
                    " · Crashed"
                } else {
                    ""
                };
                if self.crash_label != crash_label {
                    self.crash_label = crash_label;
                    self.update_title(&window);
                }
                if let Some(renderer) = &mut self.renderer
                    && let Err(error) =
                        renderer.draw(self.simulation.state(), self.camera, &self.effects)
                {
                    return self.stop_with_error(events, error);
                }
                if self.focused && window.inner_size().width > 0 && window.inner_size().height > 0 {
                    window.request_redraw();
                }
            }
            _ => {}
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let events = EventLoop::new()?;
    let mut app = App::default();
    events.run_app(&mut app)?;
    app.error.map_or(Ok(()), Err)
}
