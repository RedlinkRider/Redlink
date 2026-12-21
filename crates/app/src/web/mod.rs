//! The browser entry point: reads the IWAD the player picks and starts the
//! game.

use std::cell::RefCell;

use js_sys::Promise;
use js_sys::Uint8Array;
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{Element, Event, HtmlInputElement};

use crate::startup::load_startup_scene_from_bytes;
use crate::timing::StartupPhases;
use crate::window::run_window;
use std::sync::Arc;
use web_time::Instant;

mod graphics;
pub(crate) use graphics::WebGraphics;

type IwadChangeHandler = Closure<dyn FnMut(Event)>;

thread_local! {
    static IWAD_CHANGE_HANDLER: RefCell<Option<IwadChangeHandler>> =
        const { RefCell::new(None) };
}

#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    let document =
        web_sys::window().and_then(|window| window.document()).ok_or_else(
            || JsValue::from_str("The browser document is unavailable"),
        )?;
    let input = document
        .get_element_by_id("iwad")
        .and_then(|element| element.dyn_into::<HtmlInputElement>().ok())
        .ok_or_else(|| JsValue::from_str("The page is missing #iwad"))?;
    let status = document
        .get_element_by_id("status")
        .ok_or_else(|| JsValue::from_str("The page is missing #status"))?;

    let input_for_handler = input.clone();
    let handler = Closure::<dyn FnMut(Event)>::new(move |_| {
        let Some(file) =
            input_for_handler.files().and_then(|files| files.get(0))
        else {
            return;
        };
        input_for_handler.set_disabled(true);
        set_status(&status, "Loading IWAD…");
        let status_after_read = status.clone();
        let input_after_read = input_for_handler.clone();
        spawn_local(async move {
            let result = JsFuture::from(file.array_buffer()).await;
            match result {
                Ok(buffer) => {
                    let bytes = Uint8Array::new(&buffer).to_vec();
                    match start_iwad(bytes) {
                        Ok(()) => {
                            set_status(&status_after_read, "Starting graphics…")
                        }
                        Err(error) => {
                            set_status(&status_after_read, &error);
                            input_after_read.set_disabled(false);
                        }
                    }
                }
                Err(error) => {
                    set_status(
                        &status_after_read,
                        &format!("Could not read IWAD: {error:?}"),
                    );
                    input_after_read.set_disabled(false);
                }
            }
        });
    });
    input.add_event_listener_with_callback(
        "change",
        handler.as_ref().unchecked_ref(),
    )?;
    IWAD_CHANGE_HANDLER.with(|stored| *stored.borrow_mut() = Some(handler));
    Ok(())
}

fn start_iwad(bytes: Vec<u8>) -> Result<(), String> {
    let mut phases = StartupPhases::new(Instant::now());
    let (startup, resources) =
        load_startup_scene_from_bytes(bytes, &mut phases)
            .map_err(|error| error.to_string())?;
    run_window(
        Some(crate::startup::Startup::Level(Box::new(startup))),
        window::WindowOptions {
            resources,
            flags: window::LaunchFlags::default(),
        },
        phases,
    )
    .map_err(|error| error.to_string())
}

pub(crate) async fn next_animation_frame() {
    let promise = Promise::new(&mut |resolve, reject| {
        let callback = Closure::once_into_js(move || {
            let _ = resolve.call0(&JsValue::UNDEFINED);
        });
        let Some(window) = web_sys::window() else {
            let _ = reject.call1(
                &JsValue::UNDEFINED,
                &JsValue::from_str("The browser window is unavailable"),
            );
            return;
        };
        if let Err(error) =
            window.request_animation_frame(callback.unchecked_ref())
        {
            let _ = reject.call1(&JsValue::UNDEFINED, &error);
        }
    });
    let _ = JsFuture::from(promise).await;
}

fn set_status(status: &Element, message: &str) {
    status.set_text_content(Some(message));
}
