//! Native window lifecycle, event dispatch, and frame scheduling.

use std::io::{self, Write};
use std::sync::Arc;
use std::time::Duration;

use redlink_engine::SkillLevel;
use redlink_render::{
    FrameStatus, Renderer, ScreenFlash, SurfaceSize, screen_position,
};
use tracing::{info, warn};
use web_time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{
    DeviceEvent, DeviceId, ElementState, MouseButton, WindowEvent,
};
use winit::event_loop::{
    ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy,
};
use winit::keyboard::PhysicalKey;
use winit::window::{Window, WindowId};

use self::input::WindowInput;
use crate::AppError;
use crate::frame_stats::{self, FpsCounter, FrameStats, StartupPhases};
#[cfg(not(target_arch = "wasm32"))]
use crate::loading::LoadingComposition;
use crate::loading::LoadingScreen;
use crate::menu::{MenuAction, MenuKind};
use crate::session::Session;
use crate::startup::StartupScene;
#[cfg(target_arch = "wasm32")]
use redlink_resources::ResourceStore;

use events::{
    KeyboardContext, KeyboardEvent, KeyboardRoute, classify_keyboard_route,
    focus_changed, set_mouse_capture,
};

#[cfg(target_arch = "wasm32")]
use crate::web::WebGraphics;
#[cfg(target_arch = "wasm32")]
use std::{cell::RefCell, rc::Rc};
#[cfg(target_arch = "wasm32")]
use winit::platform::web::{EventLoopExtWebSys, WindowAttributesExtWebSys};

mod events;
pub(super) mod input;

pub(super) struct WindowOptions {
    pub(super) noclip: bool,
    pub(super) measure_frames: bool,
    pub(super) double_escape_quits: bool,
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) loader: Option<StartupLoader>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) new_game_request: Option<crate::cli::LaunchRequest>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) loading_screen_min_seconds: u16,
    #[cfg(target_arch = "wasm32")]
    pub(super) resources: Arc<ResourceStore>,
}

pub(super) fn run_window(
    startup: Option<StartupScene>,
    options: WindowOptions,
    phases: StartupPhases,
) -> Result<(), AppError> {
    let event_loop = EventLoop::new().map_err(|error| {
        platform_error("create the platform event loop", error)
    })?;
    #[cfg(not(target_arch = "wasm32"))]
    let (load_sender, load_receiver) =
        std::sync::mpsc::channel::<StartupMessage>();
    let mut handler = WindowLoop {
        startup: Some((startup, phases)),
        #[cfg(not(target_arch = "wasm32"))]
        loader: options.loader,
        #[cfg(not(target_arch = "wasm32"))]
        new_game_request: options.new_game_request,
        #[cfg(not(target_arch = "wasm32"))]
        loading_screen_min_seconds: options.loading_screen_min_seconds,
        #[cfg(not(target_arch = "wasm32"))]
        load_sender: Some(load_sender),
        #[cfg(not(target_arch = "wasm32"))]
        load_receiver,
        #[cfg(not(target_arch = "wasm32"))]
        pending_load_result: None,
        noclip: options.noclip,
        measure_frames: options.measure_frames,
        double_escape_quits: options.double_escape_quits,
        session: None,
        error: None,
        #[cfg(target_arch = "wasm32")]
        init_result: Rc::new(RefCell::new(None)),
        #[cfg(target_arch = "wasm32")]
        new_game_result: Rc::new(RefCell::new(None)),
        #[cfg(target_arch = "wasm32")]
        resources: options.resources,
        #[cfg(target_arch = "wasm32")]
        proxy: None,
        #[cfg(not(target_arch = "wasm32"))]
        proxy: Some(event_loop.create_proxy()),
    };
    #[cfg(target_arch = "wasm32")]
    {
        handler.proxy = Some(event_loop.create_proxy());
        event_loop.spawn_app(handler);
        Ok(())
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
    #[cfg(not(target_arch = "wasm32"))]
    loader: Option<StartupLoader>,
    #[cfg(not(target_arch = "wasm32"))]
    new_game_request: Option<crate::cli::LaunchRequest>,
    #[cfg(not(target_arch = "wasm32"))]
    load_sender: Option<std::sync::mpsc::Sender<StartupMessage>>,
    #[cfg(not(target_arch = "wasm32"))]
    load_receiver: std::sync::mpsc::Receiver<StartupMessage>,
    #[cfg(not(target_arch = "wasm32"))]
    pending_load_result: Option<(Instant, StartupResult)>,
    #[cfg(not(target_arch = "wasm32"))]
    loading_screen_min_seconds: u16,
    noclip: bool,
    measure_frames: bool,
    double_escape_quits: bool,
    session: Option<WindowSession>,
    error: Option<AppError>,
    #[cfg(target_arch = "wasm32")]
    init_result: Rc<RefCell<Option<Result<WebGraphics, AppError>>>>,
    #[cfg(target_arch = "wasm32")]
    new_game_result:
        Rc<RefCell<Option<Result<(StartupScene, StartupPhases), AppError>>>>,
    #[cfg(target_arch = "wasm32")]
    resources: Arc<ResourceStore>,
    proxy: Option<EventLoopProxy<()>>,
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) type StartupLoader = Box<
    dyn FnOnce(
            &mut StartupPhases,
            &mut dyn FnMut(LoadingComposition),
            &mut dyn FnMut(&'static str),
        ) -> Result<Option<StartupScene>, AppError>
        + Send,
>;

#[cfg(not(target_arch = "wasm32"))]
type StartupResult =
    Result<Box<(Option<StartupScene>, StartupPhases)>, Box<AppError>>;

#[cfg(not(target_arch = "wasm32"))]
enum StartupMessage {
    Composition(LoadingComposition),
    Status(&'static str),
    Finished(StartupResult),
}

impl ApplicationHandler for WindowLoop {
    fn resumed(&mut self, _event_loop: &ActiveEventLoop) {
        #[cfg(target_arch = "wasm32")]
        {
            let Some(proxy) = self.proxy.as_ref().cloned() else {
                return;
            };
            let init_result = Rc::clone(&self.init_result);
            wasm_bindgen_futures::spawn_local(async move {
                let graphics = WebGraphics::start().await;
                *init_result.borrow_mut() = Some(graphics);
                let _ = proxy.send_event(());
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some((startup, mut phases)) = self.startup.take() {
                let result = if self.loader.is_some() {
                    WindowSession::new_loading(
                        _event_loop,
                        self.noclip,
                        self.measure_frames,
                        self.double_escape_quits,
                        phases.clone(),
                    )
                } else {
                    WindowSession::new(
                        _event_loop,
                        startup,
                        self.noclip,
                        self.measure_frames,
                        self.double_escape_quits,
                        phases.clone(),
                    )
                };
                match result {
                    Ok(session) => {
                        self.session = Some(session);
                        if self.loader.is_some() {
                            phases.mark("window", Instant::now());
                        }
                        self.start_loader(phases);
                        if self.error.is_some() {
                            _event_loop.exit();
                        }
                    }
                    Err(error) => {
                        self.error = Some(error);
                        _event_loop.exit();
                    }
                }
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn user_event(&mut self, event_loop: &ActiveEventLoop, _: ()) {
        match self.load_receiver.try_recv() {
            Ok(StartupMessage::Composition(composition)) => {
                if let Some(session) = self.session.as_mut()
                    && let Some(loading) = &mut session.loading
                    && let Err(error) = loading
                        .set_composition(&mut session.renderer, composition)
                {
                    if session.loading_for_new_game {
                        warn!(%error, "could not update the new-game loading screen");
                        session.cancel_new_game_loading();
                        return;
                    }
                    self.error = Some(error);
                    event_loop.exit();
                    return;
                }
                if let Some(session) = self.session.as_ref() {
                    session.window.request_redraw();
                }
            }
            Ok(StartupMessage::Status(status)) => {
                if let Some(session) = self.session.as_ref() {
                    session
                        .window
                        .set_title(&format!("Redlink — Loading: {status}"));
                }
            }
            Ok(StartupMessage::Finished(result)) => {
                match self.defer_load_result(result) {
                    Ok(()) => return,
                    Err(result) => {
                        self.finish_load_result(event_loop, result);
                        return;
                    }
                }
            }
            Err(_) => {
                return;
            }
        }
        if let Some(session) = self.session.as_ref() {
            session.window.request_redraw();
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn user_event(&mut self, event_loop: &ActiveEventLoop, _: ()) {
        if let Some(result) = self.init_result.borrow_mut().take() {
            if let Some((startup, phases)) = self.startup.take() {
                match result.and_then(|graphics| {
                    let window = event_loop
                        .create_window(
                            Window::default_attributes()
                                .with_title("Redlink")
                                .with_inner_size(LogicalSize::new(1280, 720))
                                .with_canvas(Some(graphics.canvas)),
                        )
                        .map_err(|error| {
                            platform_error("create the Redlink canvas", error)
                        })?;
                    let size = window.inner_size();
                    let mut renderer = graphics.renderer;
                    renderer.resize(SurfaceSize::new(size.width, size.height));
                    WindowSession::with_renderer(
                        Arc::new(window),
                        renderer,
                        startup,
                        self.noclip,
                        self.measure_frames,
                        self.double_escape_quits,
                        phases,
                    )
                }) {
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
            return;
        }

        let Some(result) = self.new_game_result.borrow_mut().take() else {
            return;
        };
        match result {
            Ok(startup) => {
                let (startup, mut phases) = *startup;
                if let Some(session) = self.session.as_mut()
                    && let Err(error) = session.finish_loading(
                        Some(startup),
                        self.noclip,
                        self.measure_frames,
                        &mut phases,
                    )
                {
                    warn!(%error, "could not finish loading the selected new game");
                    session.cancel_new_game_loading();
                    set_web_status(&format!(
                        "Could not start the selected game: {error}"
                    ));
                    return;
                }
                if let Some(session) = self.session.as_ref() {
                    set_web_status(&format!(
                        "{}. Click the game to capture the mouse. WASD moves; Esc opens the menu.",
                        session.renderer.adapter().backend,
                    ));
                    session.window.request_redraw();
                }
            }
            Err(error) => {
                warn!(%error, "could not load the selected browser game");
                if let Some(session) = self.session.as_mut() {
                    session.cancel_new_game_loading();
                }
                set_web_status(&format!(
                    "Could not start the selected game: {error}"
                ));
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        let (outcome, pending_new_game, campaign_transition) = {
            let Some(session) =
                self.session.as_mut().filter(|s| s.window.id() == window_id)
            else {
                return;
            };
            let outcome = session.handle_event(event);
            let pending_new_game = session.pending_new_game.take();
            let campaign_transition =
                session.session.take_campaign_transition();
            (outcome, pending_new_game, campaign_transition)
        };
        if let Some(transition) = campaign_transition
            && let Err(error) = self.start_campaign_transition(transition)
        {
            if let Some(session) = self.session.as_mut() {
                session.cancel_new_game_loading();
            }
            warn!(%error, "could not load the next campaign map");
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some((episode, skill)) = pending_new_game
            && let Err(error) = self.start_new_game_loader(episode, skill)
        {
            self.error = Some(error);
            event_loop.exit();
            return;
        }
        #[cfg(target_arch = "wasm32")]
        if let Some((episode, skill)) = pending_new_game
            && let Err(error) = self.start_new_game_loader(episode, skill)
        {
            if let Some(session) = self.session.as_mut() {
                if session.loading_for_new_game {
                    session.cancel_new_game_loading();
                } else {
                    session.close_menu_and_resume();
                }
            }
            set_web_status(&format!(
                "Could not start the selected game: {error}"
            ));
        }
        match outcome {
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
            session.input.gameplay.add_look_delta(x as f32, y as f32);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some((deadline, _)) = &self.pending_load_result {
            let now = Instant::now();
            if *deadline <= now {
                if let Some((_, result)) = self.pending_load_result.take() {
                    self.finish_load_result(event_loop, result);
                }
            } else {
                let next_redraw =
                    (now + Duration::from_millis(33)).min(*deadline);
                event_loop
                    .set_control_flow(ControlFlow::WaitUntil(next_redraw));
                if let Some(session) = self.session.as_ref() {
                    session.window.request_redraw();
                }
                return;
            }
        }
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

#[cfg(target_arch = "wasm32")]
impl WindowLoop {
    fn start_campaign_transition(
        &mut self,
        transition: crate::session::CampaignTransition,
    ) -> Result<(), AppError> {
        let Some(session) = self.session.as_mut() else { return Ok(()) };
        session.begin_campaign_loading();
        let mut phases = StartupPhases::new(Instant::now());
        let startup = crate::startup::load_campaign_scene(
            transition.resources,
            transition.map,
            transition.skill,
            transition.inventory,
            transition.keys,
            &mut phases,
            &mut |_| {},
        )?;
        session.finish_loading(
            Some(startup),
            self.noclip,
            self.measure_frames,
            &mut phases,
        )?;
        session.window.set_title("Redlink");
        session.window.request_redraw();
        Ok(())
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl WindowLoop {
    fn start_campaign_transition(
        &mut self,
        transition: crate::session::CampaignTransition,
    ) -> Result<(), AppError> {
        let Some(sender) = self.load_sender.as_ref().cloned() else {
            return Ok(());
        };
        let Some(proxy) = self.proxy.as_ref().cloned() else {
            return Ok(());
        };
        let Some(session) = self.session.as_mut() else { return Ok(()) };
        session.begin_campaign_loading();
        session.window.request_redraw();
        info!(map = %transition.map.as_str(), "starting campaign map load");
        let mut phases = StartupPhases::new(Instant::now());
        let status_sender = sender.clone();
        let status_proxy = proxy.clone();
        std::thread::Builder::new()
            .name("redlink-campaign-map".to_owned())
            .spawn(move || {
                let mut emit_status = |status| {
                    info!(stage = status, "campaign map loading stage");
                    let _ = status_sender.send(StartupMessage::Status(status));
                    let _ = status_proxy.send_event(());
                };
                let result = crate::startup::load_campaign_scene(
                    transition.resources,
                    transition.map,
                    transition.skill,
                    transition.inventory,
                    transition.keys,
                    &mut phases,
                    &mut emit_status,
                )
                .map(|startup| Box::new((Some(startup), phases)))
                .map_err(Box::new);
                let _ = sender.send(StartupMessage::Finished(result));
                let _ = proxy.send_event(());
            })
            .map_err(|error| {
                platform_error("start the campaign map loader", error)
            })?;
        Ok(())
    }

    fn defer_load_result(
        &mut self,
        result: StartupResult,
    ) -> Result<(), StartupResult> {
        if result.is_err() || self.loading_screen_min_seconds == 0 {
            return Err(result);
        }
        let Some(started_at) = self
            .session
            .as_ref()
            .and_then(|session| session.loading_started_at)
        else {
            return Err(result);
        };
        let minimum =
            Duration::from_secs(u64::from(self.loading_screen_min_seconds));
        let deadline = started_at + minimum;
        if deadline <= Instant::now() {
            return Err(result);
        }
        self.pending_load_result = Some((deadline, result));
        if let Some(session) = self.session.as_ref() {
            session.window.request_redraw();
        }
        Ok(())
    }

    fn finish_load_result(
        &mut self,
        event_loop: &ActiveEventLoop,
        result: StartupResult,
    ) {
        match result {
            Ok(startup) => {
                let (startup, mut phases) = *startup;
                if let Some(session) = self.session.as_mut()
                    && let Err(error) = session.finish_loading(
                        startup,
                        self.noclip,
                        self.measure_frames,
                        &mut phases,
                    )
                {
                    if session.loading_for_new_game {
                        warn!(%error, "could not finish loading the selected new game");
                        session.cancel_new_game_loading();
                        return;
                    }
                    self.error = Some(error);
                    event_loop.exit();
                    return;
                }
            }
            Err(error) => {
                if let Some(session) = self.session.as_mut()
                    && session.loading_for_new_game
                {
                    warn!(%error, "could not start the selected new game");
                    session.cancel_new_game_loading();
                    return;
                }
                self.error = Some(*error);
                event_loop.exit();
                return;
            }
        }
        if let Some(session) = self.session.as_ref() {
            session.window.set_title("Redlink");
            session.window.request_redraw();
        }
    }

    fn start_loader(&mut self, mut phases: StartupPhases) {
        let Some(loader) = self.loader.take() else {
            return;
        };
        let Some(sender) = self.load_sender.as_ref().cloned() else {
            return;
        };
        let Some(proxy) = self.proxy.as_ref().cloned() else {
            return;
        };
        let artwork_sender = sender.clone();
        let artwork_proxy = proxy.clone();
        let result = std::thread::Builder::new()
            .name("redlink-startup".to_owned())
            .spawn(move || {
                let mut emit_composition = |composition| {
                    let _ = artwork_sender
                        .send(StartupMessage::Composition(composition));
                    let _ = artwork_proxy.send_event(());
                };
                let mut emit_status = |status| {
                    info!(stage = status, "startup loading stage");
                    let _ = artwork_sender.send(StartupMessage::Status(status));
                    let _ = artwork_proxy.send_event(());
                };
                let result = loader(
                    &mut phases,
                    &mut emit_composition,
                    &mut emit_status,
                )
                .map(|startup| Box::new((startup, phases)))
                .map_err(Box::new);
                let _ = sender.send(StartupMessage::Finished(result));
                let _ = proxy.send_event(());
            });
        if let Err(error) = result {
            self.error =
                Some(platform_error("start the WAD loading worker", error));
        }
    }

    fn start_new_game_loader(
        &mut self,
        episode: Option<u8>,
        skill: SkillLevel,
    ) -> Result<(), AppError> {
        let Some(mut request) = self.new_game_request.clone() else {
            return Ok(());
        };
        request.warp = episode.map_or_else(
            || vec!["1".to_owned()],
            |episode| vec![episode.to_string(), "1".to_owned()],
        );
        request.skill = Some(skill.number());
        let Some(sender) = self.load_sender.as_ref().cloned() else {
            return Ok(());
        };
        let Some(proxy) = self.proxy.as_ref().cloned() else {
            return Ok(());
        };
        let Some(session) = self.session.as_mut() else {
            return Ok(());
        };
        session.begin_loading()?;
        let mut phases = StartupPhases::new(Instant::now());
        let artwork_sender = sender.clone();
        let artwork_proxy = proxy.clone();
        std::thread::Builder::new()
            .name("redlink-new-game".to_owned())
            .spawn(move || {
                let mut emit_composition = |composition| {
                    let _ = artwork_sender
                        .send(StartupMessage::Composition(composition));
                    let _ = artwork_proxy.send_event(());
                };
                let mut emit_status = |status| {
                    info!(stage = status, "startup loading stage");
                    let _ = artwork_sender.send(StartupMessage::Status(status));
                    let _ = artwork_proxy.send_event(());
                };
                let result = crate::startup::load_startup_scene(
                    &request,
                    &mut phases,
                    &mut emit_composition,
                    &mut emit_status,
                )
                .map(|startup| Box::new((startup, phases)))
                .map_err(Box::new);
                let _ = sender.send(StartupMessage::Finished(result));
                let _ = proxy.send_event(());
            })
            .map_err(|error| {
                platform_error("start the new-game loader", error)
            })?;
        Ok(())
    }
}

#[cfg(target_arch = "wasm32")]
impl WindowLoop {
    fn start_new_game_loader(
        &mut self,
        episode: Option<u8>,
        skill: SkillLevel,
    ) -> Result<(), AppError> {
        let proxy = self.proxy.as_ref().cloned().ok_or_else(|| {
            platform_error(
                "schedule the new-game load",
                "event loop proxy is unavailable",
            )
        })?;
        let Some(session) = self.session.as_mut() else {
            return Err(platform_error(
                "start the new game",
                "window session is unavailable",
            ));
        };
        session.begin_loading()?;
        session.window.request_redraw();

        let resources = Arc::clone(&self.resources);
        let result_cell = Rc::clone(&self.new_game_result);
        wasm_bindgen_futures::spawn_local(async move {
            // Let the browser present the loading screen before map decoding
            // runs on its single UI thread.
            crate::web::next_animation_frame().await;
            crate::web::next_animation_frame().await;
            let mut phases = StartupPhases::new(Instant::now());
            let result = crate::startup::load_new_game_from_resources(
                &resources,
                episode,
                skill,
                &mut phases,
            )
            .map(|startup| (startup, phases));
            *result_cell.borrow_mut() = Some(result);
            let _ = proxy.send_event(());
        });
        Ok(())
    }
}

struct WindowSession {
    window: Arc<Window>,
    renderer: Renderer<'static>,
    session: Session,
    loading: Option<LoadingScreen>,
    simulate_gameplay: bool,
    double_escape_quits: bool,
    input: WindowInput,
    cursor_position: [f32; 2],
    focused: bool,
    last_frame: Instant,
    retry_at: Option<Instant>,
    frame_stats: Option<FrameStats>,
    fps_counter: FpsCounter,
    visibility_samples: u64,
    pending_new_game: Option<(Option<u8>, SkillLevel)>,
    loading_for_new_game: bool,
    loading_started_at: Option<Instant>,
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

    #[cfg(not(target_arch = "wasm32"))]
    fn new_loading(
        event_loop: &ActiveEventLoop,
        noclip: bool,
        measure_frames: bool,
        double_escape_quits: bool,
        phases: StartupPhases,
    ) -> Result<Self, AppError> {
        let mut session = Self::new(
            event_loop,
            None,
            noclip,
            measure_frames,
            double_escape_quits,
            phases,
        )?;
        session.window.set_title("Redlink — Loading");
        session.loading = Some(LoadingScreen::new());
        session.loading_started_at = Some(Instant::now());
        Ok(session)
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
        let mut input = WindowInput {
            resume_capture: session.has_scene() && !focused,
            ..WindowInput::default()
        };
        #[cfg(target_arch = "wasm32")]
        let input = WindowInput::default();
        #[cfg(not(target_arch = "wasm32"))]
        if session.has_scene() && focused {
            set_mouse_capture(&window, &mut input, true);
        }
        Ok(Self {
            window,
            renderer,
            session,
            loading: None,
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
            pending_new_game: None,
            loading_for_new_game: false,
            loading_started_at: None,
        })
    }

    fn finish_loading(
        &mut self,
        startup: Option<StartupScene>,
        noclip: bool,
        measure_frames: bool,
        phases: &mut StartupPhases,
    ) -> Result<(), AppError> {
        self.session = Session::new(
            startup,
            noclip,
            measure_frames,
            window_aspect(
                self.renderer.surface_size().width,
                self.renderer.surface_size().height,
            ),
            phases,
            &mut self.renderer,
        )?;
        self.loading = None;
        self.loading_for_new_game = false;
        self.loading_started_at = None;
        self.simulate_gameplay = !noclip;
        #[cfg(not(target_arch = "wasm32"))]
        if self.session.has_scene() && self.focused {
            set_mouse_capture(&self.window, &mut self.input, true);
        }
        #[cfg(target_arch = "wasm32")]
        self.window.request_redraw();
        Ok(())
    }

    fn begin_loading(&mut self) -> Result<(), AppError> {
        // Cover the last gameplay frame immediately. The loading renderer may
        // not have its artwork composed yet, so the first loading frame must
        // still be a clean surface instead of the previous map.
        self.renderer.set_screen_flash(ScreenFlash {
            color: [0.0, 0.0, 0.0],
            strength: 1.0,
        })?;
        self.renderer.set_screen_border_fill(None)?;
        self.loading = Some(LoadingScreen::new());
        self.loading_for_new_game = true;
        self.loading_started_at = Some(Instant::now());
        self.window.set_title("Redlink — Loading");
        self.window.request_redraw();
        Ok(())
    }

    fn begin_campaign_loading(&mut self) {
        // Keep the intermission page visible while the next map is prepared.
        // The old runtime and renderer scene have already been released.
        self.loading_for_new_game = true;
        self.loading_started_at = Some(Instant::now());
        self.window.set_title("Redlink — Loading");
        self.window.request_redraw();
    }

    fn cancel_new_game_loading(&mut self) {
        self.loading = None;
        self.loading_for_new_game = false;
        self.loading_started_at = None;
        self.window.set_title("Redlink");
        #[cfg(not(target_arch = "wasm32"))]
        if self.focused && self.session.has_scene() {
            set_mouse_capture(&self.window, &mut self.input, true);
        }
        self.window.request_redraw();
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
                let code = match event.physical_key {
                    PhysicalKey::Code(code) => Some(code),
                    _ => None,
                };
                let route = classify_keyboard_route(
                    KeyboardEvent {
                        code,
                        pressed,
                        repeat: event.repeat,
                        synthetic: is_synthetic,
                    },
                    KeyboardContext {
                        has_scene: self.session.has_scene(),
                        menu: self.session.menu_kind(),
                        double_escape_quits: self.double_escape_quits,
                        mouse_captured: self.input.mouse_captured,
                    },
                );
                match route {
                    KeyboardRoute::Ignore => {}
                    KeyboardRoute::OpenMenu(kind) => self.open_menu(kind),
                    KeyboardRoute::CloseMenu => self.close_menu_and_resume(),
                    KeyboardRoute::CloseWindow => return Ok(true),
                    KeyboardRoute::ReleaseMouse => {
                        set_mouse_capture(&self.window, &mut self.input, false);
                    }
                    KeyboardRoute::MenuKey(code) => {
                        let action = self.session.menu_key(code);
                        return self.apply_menu_action(action);
                    }
                    KeyboardRoute::ChangeHudSize(direction) => {
                        self.session
                            .change_view_size(&mut self.renderer, direction);
                        self.window.request_redraw();
                    }
                    KeyboardRoute::ForwardGameplayKey { code, pressed } => {
                        let handled =
                            self.session.automap.as_mut().is_some_and(
                                |automap| automap.set_key(code, pressed),
                            );
                        if !pressed || !handled {
                            self.input.set_key(code, pressed);
                        }
                    }
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } if self.session.menu_open() => {
                let point = self.menu_cursor_position();
                let action = self.session.menu_click(point);
                return self.apply_menu_action(action);
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } if self.session.intermission_active() => {
                self.input.gameplay.set_action(
                    redlink_input::Action::Attack,
                    state == ElementState::Pressed,
                );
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
        if let Some(loading) = &mut self.loading {
            loading.draw(&mut self.renderer)?;
        } else {
            self.session.update(
                &mut self.input.gameplay,
                frame_time.as_secs_f32().min(0.1),
                simulate_gameplay,
                (size.width, size.height),
                &mut self.renderer,
            )?;
        }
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
        screen_position(
            [
                x * surface.width as f32 / window.width.max(1) as f32,
                y * surface.height as f32 / window.height.max(1) as f32,
            ],
            surface.width,
            surface.height,
        )
    }

    fn apply_menu_action(
        &mut self,
        action: Option<MenuAction>,
    ) -> Result<bool, AppError> {
        match action {
            Some(MenuAction::Resume) => {
                self.close_menu_and_resume();
                Ok(false)
            }
            Some(MenuAction::NewGame { episode, skill }) => {
                self.session.close_menu();
                self.input.clear_gameplay();
                set_mouse_capture(&self.window, &mut self.input, false);
                self.pending_new_game = Some((episode, skill));
                Ok(false)
            }
            Some(MenuAction::ToggleNoclip) => {
                self.session.toggle_noclip();
                Ok(false)
            }
            Some(MenuAction::ToggleFps) => {
                self.session.toggle_fps();
                Ok(false)
            }
            Some(MenuAction::Quit) => Ok(true),
            None => Ok(false),
        }
    }

    fn open_menu(&mut self, kind: MenuKind) {
        self.input.clear_gameplay();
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
