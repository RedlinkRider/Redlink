//! Native window lifecycle, event dispatch, and frame scheduling.

use std::io::{self, Write};
use std::sync::Arc;
use std::time::Duration;

use redlink_render::{
    FrameStatus, Renderer, SurfaceSize, virtual_screen_position,
};
use tracing::{info, warn};
use web_time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{
    DeviceEvent, DeviceId, ElementState, MouseButton, WindowEvent,
};
#[cfg(target_arch = "wasm32")]
use winit::event_loop::EventLoopProxy;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

use crate::AppError;
use crate::controls::InputState;
use crate::frame_stats::{self, FpsCounter, FrameStats, StartupPhases};
use crate::menu::{MenuAction, MenuKind};
use crate::session::Session;
use crate::startup::StartupScene;

use events::{focus_changed, handle_key, set_mouse_capture};

#[cfg(target_arch = "wasm32")]
use std::{cell::RefCell, rc::Rc};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use winit::platform::web::{
    EventLoopExtWebSys, WindowAttributesExtWebSys, WindowExtWebSys,
};

mod events;

pub(super) fn run_window(
    startup: Option<StartupScene>,
    noclip: bool,
    measure_frames: bool,
    double_escape_quits: bool,
    phases: StartupPhases,
) -> Result<(), AppError> {
    let event_loop = EventLoop::new().map_err(|error| {
        platform_error("create the platform event loop", error)
    })?;
    let mut handler = WindowLoop {
        startup: Some((startup, phases)),
        noclip,
        measure_frames,
        double_escape_quits,
        session: None,
        error: None,
        #[cfg(target_arch = "wasm32")]
        init_result: Rc::new(RefCell::new(None)),
        #[cfg(target_arch = "wasm32")]
        proxy: None,
    };
    #[cfg(target_arch = "wasm32")]
    {
        handler.proxy = Some(event_loop.create_proxy());
        event_loop.spawn_app(handler);
        return Ok(());
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        event_loop.run_app(&mut handler).map_err(|error| {
            platform_error("run the platform event loop", error)
        })?;
        handler.error.map_or(Ok(()), Err)
    }
}

struct WindowLoop {
    startup: Option<(Option<StartupScene>, StartupPhases)>,
    noclip: bool,
    measure_frames: bool,
    double_escape_quits: bool,
    session: Option<WindowSession>,
    error: Option<AppError>,
    #[cfg(target_arch = "wasm32")]
    init_result: Rc<RefCell<Option<Result<WindowSession, AppError>>>>,
    #[cfg(target_arch = "wasm32")]
    proxy: Option<EventLoopProxy<()>>,
}

impl ApplicationHandler for WindowLoop {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        #[cfg(target_arch = "wasm32")]
        {
            let Some((startup, phases)) = self.startup.take() else {
                return;
            };
            let canvas = match web_canvas() {
                Ok(canvas) => canvas,
                Err(error) => {
                    set_web_status(&format!(
                        "Could not start Redlink: {error}"
                    ));
                    web_sys::console::error_1(&error.to_string().into());
                    self.error = Some(error);
                    event_loop.exit();
                    return;
                }
            };
            let window = match event_loop.create_window(
                Window::default_attributes()
                    .with_title("Redlink")
                    .with_inner_size(LogicalSize::new(1280, 720))
                    .with_canvas(Some(canvas)),
            ) {
                Ok(window) => Arc::new(window),
                Err(error) => {
                    let error =
                        platform_error("create the Redlink canvas", error);
                    set_web_status(&format!(
                        "Could not start Redlink: {error}"
                    ));
                    web_sys::console::error_1(&error.to_string().into());
                    self.error = Some(error);
                    event_loop.exit();
                    return;
                }
            };
            let init_result = Rc::clone(&self.init_result);
            let proxy = self.proxy.clone();
            let noclip = self.noclip;
            let measure_frames = self.measure_frames;
            let double_escape_quits = self.double_escape_quits;
            wasm_bindgen_futures::spawn_local(async move {
                let result = WindowSession::new_web(
                    window,
                    startup,
                    noclip,
                    measure_frames,
                    double_escape_quits,
                    phases,
                )
                .await;
                *init_result.borrow_mut() = Some(result);
                if let Some(proxy) = proxy {
                    let _ = proxy.send_event(());
                }
            });
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some((startup, phases)) = self.startup.take() {
                match WindowSession::new(
                    event_loop,
                    startup,
                    self.noclip,
                    self.measure_frames,
                    self.double_escape_quits,
                    phases,
                ) {
                    Ok(session) => self.session = Some(session),
                    Err(error) => {
                        self.error = Some(error);
                        event_loop.exit();
                    }
                }
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn user_event(&mut self, event_loop: &ActiveEventLoop, _: ()) {
        if let Some(result) = self.init_result.borrow_mut().take() {
            match result {
                Ok(session) => {
                    set_web_status(&format!(
                        "{}. Click the game to capture the mouse. WASD moves; Esc opens the menu.",
                        session.renderer.adapter().backend,
                    ));
                    session.window.request_redraw();
                    self.session = Some(session);
                }
                Err(error) => {
                    set_web_status(&format!(
                        "Could not start Redlink: {error}"
                    ));
                    web_sys::console::error_1(&error.to_string().into());
                    self.error = Some(error);
                    event_loop.exit();
                }
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(session) =
            self.session.as_mut().filter(|s| s.window.id() == window_id)
        else {
            return;
        };
        match session.handle_event(event) {
            Ok(false) => {}
            Ok(true) => event_loop.exit(),
            Err(error) => {
                #[cfg(target_arch = "wasm32")]
                set_web_status(&format!("Could not start Redlink: {error}"));
                self.error = Some(error);
                event_loop.exit();
            }
        }
    }

    fn device_event(
        &mut self,
        _: &ActiveEventLoop,
        _: DeviceId,
        event: DeviceEvent,
    ) {
        if let (Some(session), DeviceEvent::MouseMotion { delta: (x, y) }) =
            (&mut self.session, event)
            && session.focused
            && session.input.mouse_captured
        {
            session.input.look_x += x as f32;
            session.input.look_y += y as f32;
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(session) = &self.session {
            if let Some(retry) =
                session.retry_at.filter(|&retry| retry > Instant::now())
            {
                event_loop.set_control_flow(ControlFlow::WaitUntil(retry));
            } else {
                event_loop.set_control_flow(ControlFlow::Wait);
                session.window.request_redraw();
            }
        }
    }
}

struct WindowSession {
    window: Arc<Window>,
    renderer: Renderer<'static>,
    session: Session,
    simulate_gameplay: bool,
    double_escape_quits: bool,
    input: InputState,
    cursor_position: [f32; 2],
    focused: bool,
    last_frame: Instant,
    retry_at: Option<Instant>,
    frame_stats: Option<FrameStats>,
    fps_counter: FpsCounter,
    visibility_samples: u64,
}

impl WindowSession {
    #[cfg(not(target_arch = "wasm32"))]
    fn new(
        event_loop: &ActiveEventLoop,
        startup: Option<StartupScene>,
        noclip: bool,
        measure_frames: bool,
        double_escape_quits: bool,
        phases: StartupPhases,
    ) -> Result<Self, AppError> {
        let window = Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title("Redlink")
                        .with_inner_size(LogicalSize::new(1280, 720)),
                )
                .map_err(|error| {
                    platform_error("create the Redlink window", error)
                })?,
        );
        let size = window.inner_size();
        let renderer = Renderer::new(
            Arc::clone(&window),
            event_loop.owned_display_handle(),
            SurfaceSize::new(size.width, size.height),
        )?;
        Self::with_renderer(
            window,
            renderer,
            startup,
            noclip,
            measure_frames,
            double_escape_quits,
            phases,
        )
    }

    #[cfg(target_arch = "wasm32")]
    async fn new_web(
        window: Arc<Window>,
        startup: Option<StartupScene>,
        noclip: bool,
        measure_frames: bool,
        double_escape_quits: bool,
        phases: StartupPhases,
    ) -> Result<Self, AppError> {
        let size = window.inner_size();
        let canvas = window.canvas().ok_or(AppError::Platform {
            operation: "get the Redlink canvas",
            message: "the browser window has no canvas".to_owned(),
        })?;
        let renderer = Renderer::new_web(
            canvas,
            SurfaceSize::new(size.width, size.height),
            force_webgl2(),
        )
        .await?;
        Self::with_renderer(
            window,
            renderer,
            startup,
            noclip,
            measure_frames,
            double_escape_quits,
            phases,
        )
    }

    fn with_renderer(
        window: Arc<Window>,
        mut renderer: Renderer<'static>,
        startup: Option<StartupScene>,
        noclip: bool,
        measure_frames: bool,
        double_escape_quits: bool,
        mut phases: StartupPhases,
    ) -> Result<Self, AppError> {
        let size = renderer.surface_size();
        info!(adapter = %renderer.adapter(), "graphics adapter selected");
        if !renderer.set_vsync(!measure_frames) {
            warn!(
                "this surface waits for the display refresh, so frame times may \
                 be capped at the refresh rate; with Mesa GL, set vblank_mode=0"
            );
        }
        renderer.set_gpu_timing(measure_frames);
        phases.mark("window", Instant::now());
        let frame_stats = measure_frames
            .then(|| FrameStats::new(Instant::now(), FRAME_STATS_INTERVAL));
        let session = Session::new(
            startup,
            noclip,
            measure_frames,
            window_aspect(size.width, size.height),
            &mut phases,
            &mut renderer,
        )?;
        #[cfg(not(target_arch = "wasm32"))]
        let focused = window.has_focus();
        #[cfg(target_arch = "wasm32")]
        let focused = true;
        #[cfg(not(target_arch = "wasm32"))]
        let mut input = InputState {
            resume_capture: session.has_scene() && !focused,
            ..InputState::default()
        };
        #[cfg(target_arch = "wasm32")]
        let input = InputState::default();
        #[cfg(not(target_arch = "wasm32"))]
        if session.has_scene() && focused {
            set_mouse_capture(&window, &mut input, true);
        }
        Ok(Self {
            window,
            renderer,
            session,
            simulate_gameplay: !noclip,
            double_escape_quits,
            input,
            cursor_position: [0.0; 2],
            focused,
            frame_stats,
            fps_counter: FpsCounter::default(),
            last_frame: Instant::now(),
            retry_at: None,
            visibility_samples: 0,
        })
    }

    /// Returns true if the window should close.
    fn handle_event(&mut self, event: WindowEvent) -> Result<bool, AppError> {
        match event {
            WindowEvent::CloseRequested => return Ok(true),
            WindowEvent::RedrawRequested => self.draw()?,
            WindowEvent::Resized(size) => {
                self.renderer.resize(SurfaceSize::new(size.width, size.height));
                self.retry_at = None;
            }
            WindowEvent::Focused(focused) => {
                self.focused = focused;
                focus_changed(
                    &self.window,
                    &mut self.input,
                    self.session.automap.as_mut(),
                    focused,
                );
                self.last_frame = Instant::now();
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor_position = [position.x as f32, position.y as f32];
                if self.session.menu_open() && !self.input.mouse_captured {
                    self.session.menu_cursor_moved(self.menu_cursor_position());
                }
            }
            WindowEvent::KeyboardInput { event, is_synthetic, .. } => {
                let pressed = event.state == ElementState::Pressed;
                let is_escape =
                    event.physical_key == PhysicalKey::Code(KeyCode::Escape);
                let is_debug_menu =
                    event.physical_key == PhysicalKey::Code(KeyCode::F3);
                if pressed && !event.repeat && !is_synthetic {
                    if is_escape && self.session.has_scene() {
                        match self.session.menu_kind() {
                            Some(MenuKind::Doom)
                                if self.double_escape_quits =>
                            {
                                return Ok(true);
                            }
                            Some(_) => self.close_menu_and_resume(),
                            None => self.open_menu(MenuKind::Doom),
                        }
                        return Ok(false);
                    }
                    if is_debug_menu && self.session.has_scene() {
                        match self.session.menu_kind() {
                            Some(MenuKind::Debug) => {
                                self.close_menu_and_resume();
                            }
                            None => self.open_menu(MenuKind::Debug),
                            Some(MenuKind::Doom) => {}
                        }
                        return Ok(false);
                    }
                }
                if self.session.menu_open() {
                    if pressed && !event.repeat && !is_synthetic {
                        let action =
                            self.session.menu_key(match event.physical_key {
                                PhysicalKey::Code(code) => code,
                                _ => return Ok(false),
                            });
                        return Ok(self.apply_menu_action(action));
                    }
                    return Ok(false);
                }
                return Ok(handle_key(
                    &self.window,
                    &mut self.input,
                    self.session.automap.as_mut(),
                    event,
                    is_synthetic,
                ));
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } if self.session.menu_open() => {
                let point = self.menu_cursor_position();
                let action = self.session.menu_click(point);
                return Ok(self.apply_menu_action(action));
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed, ..
            } if self.session.has_scene() && !self.input.mouse_captured => {
                set_mouse_capture(&self.window, &mut self.input, true);
            }
            _ => {}
        }
        Ok(false)
    }

    fn draw(&mut self) -> Result<(), AppError> {
        let now = Instant::now();
        let frame_time = now.duration_since(self.last_frame);
        self.last_frame = now;
        if let Some(fps) = self.fps_counter.record(frame_time) {
            self.session.set_fps(fps);
        }
        if let Some(summary) = self
            .frame_stats
            .as_mut()
            .and_then(|stats| stats.record(now, frame_time))
        {
            let samples = self.renderer.visibility_samples();
            writeln!(
                io::stdout().lock(),
                "frame stats: {summary}; visibility samples: {}\n  {}",
                samples - self.visibility_samples,
                frame_stats::gpu_report(self.renderer.take_gpu_timings()),
            )?;
            self.visibility_samples = samples;
        }
        let size = self.renderer.surface_size();
        let simulate_gameplay =
            self.simulate_gameplay && !self.session.menu_open();
        self.session.update(
            &mut self.input,
            frame_time.as_secs_f32().min(0.1),
            simulate_gameplay,
            (size.width, size.height),
            &mut self.renderer,
        )?;
        let status = self.renderer.draw(|| {
            // Wayland aligns future redraw requests with compositor frame callbacks.
            if self.frame_stats.is_none() {
                self.window.pre_present_notify();
            }
        })?;
        if status == FrameStatus::Lost {
            self.renderer.recreate_surface(Arc::clone(&self.window))?;
        }
        self.retry_at =
            idle_frame_delay(status).map(|delay| Instant::now() + delay);
        Ok(())
    }

    fn menu_cursor_position(&self) -> [f32; 2] {
        let window = self.window.inner_size();
        let surface = self.renderer.surface_size();
        let [x, y] = self.cursor_position;
        virtual_screen_position(
            [
                x * surface.width as f32 / window.width.max(1) as f32,
                y * surface.height as f32 / window.height.max(1) as f32,
            ],
            surface.width,
            surface.height,
        )
    }

    fn apply_menu_action(&mut self, action: Option<MenuAction>) -> bool {
        match action {
            Some(MenuAction::Resume) => {
                self.close_menu_and_resume();
                false
            }
            Some(MenuAction::ToggleNoclip) => {
                self.session.toggle_noclip();
                false
            }
            Some(MenuAction::ToggleFps) => {
                self.session.toggle_fps();
                false
            }
            Some(MenuAction::Quit) => true,
            None => false,
        }
    }

    fn open_menu(&mut self, kind: MenuKind) {
        self.clear_gameplay_input();
        if let Some(automap) = self.session.automap.as_mut() {
            automap.clear_held_keys();
        }
        set_mouse_capture(&self.window, &mut self.input, false);
        self.session.open_menu(kind);
    }

    fn close_menu_and_resume(&mut self) {
        self.session.close_menu();
        if self.focused && self.session.has_scene() {
            set_mouse_capture(&self.window, &mut self.input, true);
        }
    }

    fn clear_gameplay_input(&mut self) {
        self.input.forward = false;
        self.input.backward = false;
        self.input.left = false;
        self.input.right = false;
        self.input.up = false;
        self.input.down = false;
        self.input.use_requested = false;
        self.input.noclip_toggle_requested = false;
        self.input.look_x = 0.0;
        self.input.look_y = 0.0;
    }
}

/// How often `--frame-stats` prints a summary.
const FRAME_STATS_INTERVAL: Duration = Duration::from_secs(5);

/// Frame width divided by height, or 1 for an empty window.
fn window_aspect(width: u32, height: u32) -> f64 {
    if width == 0 || height == 0 {
        1.0
    } else {
        f64::from(width) / f64::from(height)
    }
}

/// Pause between frames that could not be presented.
const IDLE_FRAME_DELAY: Duration = Duration::from_millis(16);

/// Returns how long to wait before the next frame when this one did not
/// reach the display.
///
/// Presentation normally paces the loop. A minimized, hidden or otherwise
/// unavailable surface returns immediately instead, and without a pause the
/// loop would spin a processor core for as long as the window stays that way.
fn idle_frame_delay(status: FrameStatus) -> Option<Duration> {
    match status {
        FrameStatus::Suspended | FrameStatus::Unavailable => {
            Some(IDLE_FRAME_DELAY)
        }
        FrameStatus::Presented
        | FrameStatus::Reconfigured
        | FrameStatus::Lost => None,
    }
}

fn platform_error(
    operation: &'static str,
    error: impl std::fmt::Display,
) -> AppError {
    AppError::Platform { operation, message: error.to_string() }
}

#[cfg(target_arch = "wasm32")]
fn web_canvas() -> Result<web_sys::HtmlCanvasElement, AppError> {
    web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("game"))
        .and_then(|element| element.dyn_into().ok())
        .ok_or(AppError::Platform {
            operation: "find the game canvas",
            message: "the page must contain a canvas with id=game".to_owned(),
        })
}

#[cfg(target_arch = "wasm32")]
fn force_webgl2() -> bool {
    web_sys::window()
        .and_then(|window| window.location().search().ok())
        .is_some_and(|query| {
            query
                .trim_start_matches('?')
                .split('&')
                .any(|parameter| parameter == "backend=webgl2")
        })
}

#[cfg(target_arch = "wasm32")]
fn set_web_status(message: &str) {
    if let Some(status) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("status"))
    {
        status.set_text_content(Some(message));
    }
}

#[cfg(test)]
mod tests;
