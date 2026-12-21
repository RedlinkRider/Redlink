//! Opens a renderer on the browser page's canvas.

use redlink_render::{BrowserBackend, Renderer, SurfaceSize};
use wasm_bindgen::JsCast;
use web_sys::HtmlCanvasElement;

use crate::AppError;

pub(crate) struct WebGraphics {
    pub(crate) canvas: HtmlCanvasElement,
    pub(crate) renderer: Renderer<'static>,
}

impl WebGraphics {
    pub(crate) async fn start() -> Result<Self, AppError> {
        let window = web_sys::window()
            .ok_or_else(|| canvas_error("the browser window is missing"))?;
        let canvas = window
            .document()
            .and_then(|document| document.get_element_by_id("game"))
            .and_then(|element| element.dyn_into::<HtmlCanvasElement>().ok())
            .ok_or_else(|| {
                canvas_error("the page must contain a canvas with id=game")
            })?;
        let query = window.location().search().unwrap_or_default();
        if query
            .trim_start_matches('?')
            .split('&')
            .any(|parameter| parameter == "backend=webgl2")
        {
            return Self::open(canvas, BrowserBackend::WebGl2).await;
        }

        match Self::open(canvas.clone(), BrowserBackend::WebGpu).await {
            Ok(graphics) => Ok(graphics),
            Err(webgpu) => Self::retry_webgl2(canvas).await.map_err(|webgl2| {
                AppError::Platform {
                    operation: "initialize browser graphics",
                    message: format!("WebGPU: {webgpu}; WebGL2: {webgl2}"),
                }
            }),
        }
    }

    async fn open(
        canvas: HtmlCanvasElement,
        backend: BrowserBackend,
    ) -> Result<Self, AppError> {
        // The window supplies the physical dimensions once it owns the canvas.
        let renderer =
            Renderer::new_web(canvas.clone(), SurfaceSize::new(0, 0), backend)
                .await?;
        Ok(Self { renderer, canvas })
    }

    async fn retry_webgl2(canvas: HtmlCanvasElement) -> Result<Self, AppError> {
        // A canvas that has acquired a WebGPU context cannot acquire WebGL2.
        let replacement = canvas
            .clone_node_with_deep(false)
            .ok()
            .and_then(|node| node.dyn_into::<HtmlCanvasElement>().ok())
            .ok_or_else(|| canvas_error("could not clone the game canvas"))?;
        let graphics = Self::open(replacement, BrowserBackend::WebGl2).await?;
        canvas
            .replace_with_with_node_1(&graphics.canvas)
            .map_err(|_| canvas_error("could not replace the game canvas"))?;
        Ok(graphics)
    }
}

fn canvas_error(message: &str) -> AppError {
    AppError::Platform {
        operation: "prepare the game canvas",
        message: message.to_owned(),
    }
}
