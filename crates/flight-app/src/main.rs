mod aircraft;
mod environment;
mod hud;
mod input;
mod renderer;
mod scene;
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
use std::{error::Error, sync::Arc};
#[cfg(target_arch = "wasm32")]
use web_time::Instant;

use aircraft::FlightEffects;
use flight_core::{FlightCommand, Simulation};
use input::FixedFrame;
use renderer::Renderer;
use scene::Camera;
use winit::{
    application::ApplicationHandler,
    event::{MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

#[cfg(not(target_arch = "wasm32"))]
use winit::{
    dpi::LogicalSize,
    event::{DeviceEvent, DeviceId},
};
#[cfg(target_arch = "wasm32")]
use winit::{dpi::PhysicalPosition, event_loop::EventLoopProxy, platform::web::EventLoopExtWebSys};

#[cfg(not(target_arch = "wasm32"))]
type AppEvent = ();
#[cfg(target_arch = "wasm32")]
type AppEvent = Result<Renderer, Box<dyn Error>>;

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
    #[cfg(not(target_arch = "wasm32"))]
    error: Option<Box<dyn Error>>,
    #[cfg(target_arch = "wasm32")]
    proxy: Option<EventLoopProxy<AppEvent>>,
    #[cfg(target_arch = "wasm32")]
    cursor: Option<PhysicalPosition<f64>>,
}

impl App {
    fn stop_with_error(&mut self, events: &ActiveEventLoop, error: Box<dyn Error>) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.error = Some(error);
        }
        #[cfg(target_arch = "wasm32")]
        web::status(&format!("Unable to run Island Flight. {error}"));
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

impl ApplicationHandler<AppEvent> for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if let Some(_window) = &self.window {
            #[cfg(target_arch = "wasm32")]
            {
                self.focused = _window.has_focus();
                _window.request_redraw();
            }
            return;
        }

        #[cfg(not(target_arch = "wasm32"))]
        let attributes = Window::default_attributes()
            .with_title("Island Flight")
            .with_inner_size(LogicalSize::new(1080, 680))
            .with_visible(false);
        #[cfg(target_arch = "wasm32")]
        let attributes = match web::window_attributes() {
            Ok(attributes) => attributes,
            Err(error) => return self.stop_with_error(events, error),
        };
        let window = match events.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(error) => return self.stop_with_error(events, error.into()),
        };

        self.update_title(&window);
        #[cfg(not(target_arch = "wasm32"))]
        {
            match pollster::block_on(Renderer::new(window.clone())) {
                Ok(renderer) => self.renderer = Some(renderer),
                Err(error) => return self.stop_with_error(events, error),
            }
            window.set_visible(true);
            window.request_redraw();
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.focused = window.has_focus();
            let proxy = self.proxy.clone().expect("browser event loop proxy");
            let window = window.clone();
            wasm_bindgen_futures::spawn_local(async move {
                let _ = proxy.send_event(Renderer::new(window).await);
            });
        }
        self.window = Some(window);
    }

    #[cfg(target_arch = "wasm32")]
    fn user_event(&mut self, events: &ActiveEventLoop, result: AppEvent) {
        let renderer = match result {
            Ok(renderer) => renderer,
            Err(error) => return self.stop_with_error(events, error),
        };
        if let Some(window) = &self.window {
            web::status(renderer.backend_label());
            self.renderer = Some(renderer);
            self.last_frame = None;
            window.request_redraw();
        }
    }

    fn suspended(&mut self, _: &ActiveEventLoop) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.renderer = None;
            self.window = None;
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.cursor = None;
        }
        self.frame.clear();
        self.last_frame = None;
        self.focused = false;
    }

    #[cfg(not(target_arch = "wasm32"))]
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
        #[cfg(target_arch = "wasm32")]
        let can_fly = self.renderer.is_some();
        #[cfg(not(target_arch = "wasm32"))]
        let can_fly = true;

        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                #[cfg(target_arch = "wasm32")]
                {
                    self.cursor = None;
                }
                self.frame.clear();
                self.last_frame = None;
                window.request_redraw();
            }
            #[cfg(not(target_arch = "wasm32"))]
            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size);
                }
                self.last_frame = None;
                window.request_redraw();
            }
            #[cfg(target_arch = "wasm32")]
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                self.last_frame = None;
                self.cursor = None;
                window.request_redraw();
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if self.focused && can_fly => {
                if let PhysicalKey::Code(key) = event.physical_key
                    && !event.repeat
                    && self.frame.input.key(key, event.state.is_pressed())
                {
                    self.camera = match key {
                        KeyCode::Digit1 => Camera::Overhead,
                        KeyCode::Digit2 => Camera::Chase,
                        KeyCode::Digit3 => Camera::Cockpit,
                        #[cfg(not(target_arch = "wasm32"))]
                        KeyCode::Escape => return events.exit(),
                        #[cfg(target_arch = "wasm32")]
                        KeyCode::Escape => {
                            web::blur_canvas(&window);
                            self.camera
                        }
                        _ => self.camera,
                    };
                    self.update_title(&window);
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Right,
                ..
            } if self.focused && can_fly => {
                self.frame.input.mouse_button(state.is_pressed());
            }
            #[cfg(target_arch = "wasm32")]
            WindowEvent::CursorMoved { position, .. } if self.focused && can_fly => {
                if let Some(previous) = self.cursor.replace(position) {
                    let scale = window.scale_factor();
                    self.frame.input.mouse_motion((
                        (position.x - previous.x) / scale,
                        (position.y - previous.y) / scale,
                    ));
                }
            }
            #[cfg(target_arch = "wasm32")]
            WindowEvent::CursorLeft { .. } => {
                self.cursor = None;
                self.frame.input.mouse_button(false);
            }
            WindowEvent::RedrawRequested => {
                #[cfg(not(target_arch = "wasm32"))]
                let size = window.inner_size();
                #[cfg(target_arch = "wasm32")]
                let size = web::surface_size(&window);
                let running = self.focused && can_fly && size.width > 0 && size.height > 0;
                if running {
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
                if let Some(renderer) = &mut self.renderer {
                    #[cfg(target_arch = "wasm32")]
                    renderer.resize_if_changed(size);
                    if let Err(error) =
                        renderer.draw(self.simulation.state(), self.camera, &self.effects)
                    {
                        return self.stop_with_error(events, error);
                    }
                }
                if running {
                    window.request_redraw();
                }
            }
            _ => {}
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> Result<(), Box<dyn Error>> {
    let events = EventLoop::new()?;
    let mut app = App::default();
    events.run_app(&mut app)?;
    app.error.map_or(Ok(()), Err)
}

#[cfg(target_arch = "wasm32")]
fn main() {
    console_error_panic_hook::set_once();
    match EventLoop::<AppEvent>::with_user_event().build() {
        Ok(events) => {
            let proxy = events.create_proxy();
            events.spawn_app(App {
                proxy: Some(proxy),
                ..App::default()
            });
        }
        Err(error) => web::status(&format!("Unable to start Island Flight. {error}")),
    }
}
