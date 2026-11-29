use std::{error::Error, io};

use wasm_bindgen::JsCast;
use web_sys::{Document, HtmlCanvasElement};
use winit::{
    dpi::{LogicalSize, PhysicalSize},
    platform::web::{WindowAttributesExtWebSys, WindowExtWebSys},
    window::{Window, WindowAttributes},
};

fn document() -> Option<Document> {
    web_sys::window()?.document()
}

pub(crate) fn window_attributes() -> Result<WindowAttributes, Box<dyn Error>> {
    let canvas = document()
        .and_then(|document| document.get_element_by_id("flight-canvas"))
        .and_then(|element| element.dyn_into::<HtmlCanvasElement>().ok())
        .ok_or_else(|| io::Error::other("Missing flight canvas"))?;
    // Use the canvas already placed inside the page layout.
    Ok(Window::default_attributes()
        .with_canvas(Some(canvas))
        .with_active(false)
        .with_prevent_default(true))
}

pub(crate) fn status(message: &str) {
    if let Some(status) =
        document().and_then(|document| document.get_element_by_id("flight-status"))
    {
        status.set_text_content(Some(message));
    }
}

pub(crate) fn blur_canvas(window: &Window) {
    if let Some(canvas) = window.canvas() {
        let _ = canvas.blur();
    }
}

pub(crate) fn surface_size(window: &Window) -> PhysicalSize<u32> {
    window.canvas().map_or(PhysicalSize::new(0, 0), |canvas| {
        LogicalSize::new(canvas.client_width(), canvas.client_height())
            .to_physical(window.scale_factor())
    })
}
