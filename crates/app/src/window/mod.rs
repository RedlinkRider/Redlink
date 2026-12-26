//! Native window lifecycle, event dispatch, and frame scheduling.

use std::sync::Arc;
use std::time::Duration;

use redlink_engine::SkillLevel;
use redlink_input::Action;
use redlink_render::{
    FrameStatus, Renderer, RendererSelection, ScreenFlash, SurfaceSize,
};
use tracing::{debug, info, warn};
use web_time::Instant;
use winit::application::ApplicationHandler;
#[cfg(target_arch = "wasm32")]
use winit::dpi::LogicalSize;
#[cfg(not(target_arch = "wasm32"))]
use winit::dpi::PhysicalSize;
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use winit::event_loop::{
    ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy,
};
#[cfg(not(target_arch = "wasm32"))]
use winit::window::WindowButtons;
use winit::window::{Window, WindowId};

use self::input::WindowInput;
use crate::AppError;
#[cfg(not(target_arch = "wasm32"))]
use crate::loading::LoadingComposition;
use crate::loading::LoadingScreen;
use crate::session::Session;
use crate::settings::{RedlinkSettings, Settings, WindowSize};
use crate::startup::Startup;
#[cfg(target_arch = "wasm32")]
use crate::startup::StartupScene;
use crate::timing::{FpsCounter, FrameMeasurement, StartupPhases};
#[cfg(target_arch = "wasm32")]
use redlink_resources::ResourceStore;

#[cfg(not(target_arch = "wasm32"))]
use events::set_mouse_capture;

#[cfg(target_arch = "wasm32")]
use crate::web::WebGraphics;
#[cfg(target_arch = "wasm32")]
use std::{cell::RefCell, rc::Rc};
#[cfg(target_arch = "wasm32")]
use winit::platform::web::{EventLoopExtWebSys, WindowAttributesExtWebSys};

mod events;
#[cfg(feature = "devtools")]
mod frame_report;
pub(super) mod input;
mod loading;
#[cfg(not(target_arch = "wasm32"))]
mod saves;
mod session_events;

pub(super) struct WindowOptions {
    pub(super) flags: LaunchFlags,
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) config: Option<crate::config::ConfigFile>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) saves: Option<crate::saved_game::SaveFolder>,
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
    startup: Option<Startup>,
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
        config: options.config,
        #[cfg(not(target_arch = "wasm32"))]
        saves: options.saves,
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
        flags: options.flags,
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
    startup: Option<(Option<Startup>, StartupPhases)>,
    #[cfg(not(target_arch = "wasm32"))]
    config: Option<crate::config::ConfigFile>,
    #[cfg(not(target_arch = "wasm32"))]
    saves: Option<crate::saved_game::SaveFolder>,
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
    flags: LaunchFlags,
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
        ) -> Result<Option<Startup>, AppError>
        + Send,
>;

#[cfg(not(target_arch = "wasm32"))]
type StartupResult =
    Result<Box<(Option<Startup>, StartupPhases)>, Box<AppError>>;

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
                let window_size = self
                    .config
                    .as_ref()
                    .map(|file| file.load().redlink.window_size)
                    .unwrap_or_default();
                let result = if self.loader.is_some() {
                    WindowSession::new_loading(
                        _event_loop,
                        self.flags,
                        phases.clone(),
                        window_size,
                    )
                } else {
                    WindowSession::new(
                        _event_loop,
                        startup,
                        self.flags,
                        phases.clone(),
                        window_size,
                    )
                };
                match result {
                    Ok(mut session) => {
                        session.attach_config(self.config.take());
                        session.saves.folder = self.saves.take();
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
                if let Some(session) = self.session.as_mut() {
                    let redraw = match &mut session.loading {
                        Some(loading) => loading.set_status(status),
                        None => session.session.set_map_loading_status(status),
                    };
                    if redraw {
                        session.window.request_redraw();
                    }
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
                        self.flags,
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
                        Some(Startup::Level(Box::new(startup))),
                        self.flags,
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
            #[cfg(not(target_arch = "wasm32"))]
            session.save_config();
            let pending_new_game = session.pending_new_game.take();
            let campaign_transition =
                session.session.take_campaign_transition();
            (outcome, pending_new_game, campaign_transition)
        };
        if let Some(transition) = campaign_transition
            && let Err(error) = self.start_campaign_transition(transition)
        {
            warn!(%error, "could not load the next campaign map");
            if let Some(session) = self.session.as_mut() {
                session.cancel_loading(&error);
            }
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
            let [x, y] = session.settings.look_delta(x as f32, y as f32);
            session.input.gameplay.add_look_delta(x, y);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(session) = &self.session
            && let Some(deadline) = session.quit_at
        {
            let now = Instant::now();
            if deadline <= now {
                event_loop.exit();
                return;
            }
            // Keep the menu drawing while the quit sound plays.
            session.window.request_redraw();
            let next = (now + Duration::from_millis(33)).min(deadline);
            event_loop.set_control_flow(ControlFlow::WaitUntil(next));
            return;
        }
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

struct WindowSession {
    window: Arc<Window>,
    renderer: Renderer<'static>,
    session: Session,
    #[cfg(not(target_arch = "wasm32"))]
    audio: crate::audio::AudioManager,
    loading: Option<LoadingScreen>,
    /// Whether `--dev-freeze` or Dev Settings stops the world.
    freeze: bool,
    double_escape_quits: bool,
    input: WindowInput,
    binding_capture: Option<Action>,
    cursor_position: [f32; 2],
    focused: bool,
    last_frame: Instant,
    retry_at: Option<Instant>,
    /// When the window closes after a confirmed quit and its sound.
    quit_at: Option<Instant>,
    measures_frames: bool,
    #[cfg(feature = "devtools")]
    frame_report: Option<frame_report::FrameReport>,
    fps_counter: FpsCounter,
    pending_new_game: Option<(Option<u8>, SkillLevel)>,
    loading_for_new_game: bool,
    loading_started_at: Option<Instant>,
    ghost_monsters: bool,
    /// Engine quirks chosen in the debug menu, kept from level to level.
    compatibility: redlink_definitions::CompatibilityFlags,
    settings: Settings,
    redlink_settings: RedlinkSettings,
    #[cfg(not(target_arch = "wasm32"))]
    requested_window_size: Option<WindowSize>,
    /// The configuration file and what it last held.
    #[cfg(not(target_arch = "wasm32"))]
    config: Option<(crate::config::ConfigFile, crate::config::Config)>,
    #[cfg(not(target_arch = "wasm32"))]
    saves: saves::Saves,
    melt: Option<crate::wipe::Melt>,
    /// The secret exit a loading campaign map keeps; new games clear it.
    carried_did_secret: bool,
    /// Draws the melt's column starts, as the original's menu random does.
    random: fastrand::Rng,
}

impl WindowSession {
    #[cfg(not(target_arch = "wasm32"))]
    fn new(
        event_loop: &ActiveEventLoop,
        startup: Option<Startup>,
        flags: LaunchFlags,
        phases: StartupPhases,
        window_size: WindowSize,
    ) -> Result<Self, AppError> {
        let attributes = match window_size {
            WindowSize::Preset { width, height } => {
                Window::default_attributes()
                    .with_title("Redlink")
                    .with_inner_size(PhysicalSize::new(width, height))
                    .with_enabled_buttons(WindowButtons::all())
            }
            WindowSize::Maximized => Window::default_attributes()
                .with_title("Redlink")
                .with_enabled_buttons(WindowButtons::all())
                .with_maximized(true),
        };
        let window = Arc::new(event_loop.create_window(attributes).map_err(
            |error| platform_error("create the Redlink window", error),
        )?);
        let size = window.inner_size();
        let renderer = Renderer::new_with_selection(
            Arc::clone(&window),
            event_loop.owned_display_handle(),
            SurfaceSize::new(size.width, size.height),
            flags.renderer,
        )?;
        Self::with_renderer(window, renderer, startup, flags, phases)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn new_loading(
        event_loop: &ActiveEventLoop,
        flags: LaunchFlags,
        phases: StartupPhases,
        window_size: WindowSize,
    ) -> Result<Self, AppError> {
        let mut session =
            Self::new(event_loop, None, flags, phases, window_size)?;
        session.loading = Some(LoadingScreen::new());
        session.loading_started_at = Some(Instant::now());
        Ok(session)
    }

    fn with_renderer(
        window: Arc<Window>,
        mut renderer: Renderer<'static>,
        startup: Option<Startup>,
        flags: LaunchFlags,
        mut phases: StartupPhases,
    ) -> Result<Self, AppError> {
        let size = renderer.surface_size();
        info!(adapter = %renderer.adapter(), "graphics adapter selected");
        let vsync = !flags.measure_frames.enabled();
        set_vsync(&mut renderer, vsync);
        renderer.set_gpu_timing(flags.measure_frames.enabled());
        phases.mark("window", Instant::now());
        #[cfg(feature = "devtools")]
        let frame_report = match flags.measure_frames {
            FrameMeasurement::On { turn, fire, god } => {
                Some(frame_report::FrameReport::new(turn, fire, god))
            }
            FrameMeasurement::Off => None,
        };
        let session = Session::new(
            startup,
            flags.noclip,
            flags.measure_frames.enabled(),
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
            #[cfg(not(target_arch = "wasm32"))]
            audio: crate::audio::AudioManager::new(
                flags.no_sound,
                flags.no_music,
                flags.no_sfx,
            ),
            loading: None,
            freeze: flags.freeze,
            double_escape_quits: flags.double_escape_quits,
            input,
            binding_capture: None,
            cursor_position: [0.0; 2],
            focused,
            measures_frames: flags.measure_frames.enabled(),
            #[cfg(feature = "devtools")]
            frame_report,
            fps_counter: FpsCounter::default(),
            last_frame: Instant::now(),
            retry_at: None,
            quit_at: None,
            pending_new_game: None,
            loading_for_new_game: false,
            loading_started_at: None,
            ghost_monsters: true,
            compatibility: redlink_definitions::CompatibilityFlags::DEFAULT,
            settings: Settings::default(),
            redlink_settings: RedlinkSettings {
                vsync,
                ..RedlinkSettings::default()
            },
            #[cfg(not(target_arch = "wasm32"))]
            requested_window_size: None,
            #[cfg(not(target_arch = "wasm32"))]
            config: None,
            #[cfg(not(target_arch = "wasm32"))]
            saves: saves::Saves::default(),
            melt: None,
            carried_did_secret: false,
            random: fastrand::Rng::with_seed(0),
        })
    }

    fn set_vsync(&mut self, enabled: bool) {
        set_vsync(&mut self.renderer, enabled);
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn apply_window_size(&mut self, size: WindowSize) {
        match size {
            WindowSize::Maximized => {
                self.requested_window_size =
                    (!self.window.is_maximized()).then_some(size);
                self.window.set_maximized(true);
            }
            WindowSize::Preset { width, height } => {
                let requested = PhysicalSize::new(width, height);
                if self.window.is_maximized() {
                    self.requested_window_size = Some(size);
                    self.window.set_maximized(false);
                    return;
                }
                if self.window.inner_size() == requested {
                    self.requested_window_size = None;
                    return;
                }
                self.requested_window_size = None;
                if let Some(actual) = self.window.request_inner_size(requested)
                {
                    self.renderer
                        .resize(SurfaceSize::new(actual.width, actual.height));
                    self.requested_window_size = None;
                    self.retry_at = None;
                    self.window.request_redraw();
                }
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn observe_window_size(&mut self, actual: PhysicalSize<u32>) {
        if let Some(requested) = self.requested_window_size {
            match requested {
                WindowSize::Maximized if self.window.is_maximized() => {
                    self.requested_window_size = None;
                }
                WindowSize::Preset { .. } if !self.window.is_maximized() => {
                    self.apply_window_size(requested);
                }
                _ => {}
            }
            return;
        }
        let observed = if self.window.is_maximized() {
            Some(WindowSize::Maximized)
        } else {
            WindowSize::for_resolution(actual.width, actual.height)
        };
        if let Some(observed) = observed
            && self.redlink_settings.window_size != observed
        {
            self.redlink_settings.window_size = observed;
            self.apply_settings();
        }
    }

    /// Loads the settings `file` holds, and saves them there from now on.
    #[cfg(not(target_arch = "wasm32"))]
    fn attach_config(&mut self, file: Option<crate::config::ConfigFile>) {
        let Some(file) = file else { return };
        let config = file.load();
        self.settings = config.settings;
        self.redlink_settings = config.redlink.clone();
        self.input.bindings.clone_from(&self.redlink_settings.bindings);
        self.apply_window_size(config.redlink.window_size);
        set_vsync(&mut self.renderer, config.redlink.vsync);
        self.renderer.set_screen_blocks(config.screen_blocks);
        self.renderer.set_gamma(config.gamma);
        self.compatibility = config.compatibility;
        self.ghost_monsters = config.ghost_monsters;
        self.session.set_compatibility_flags(config.compatibility);
        self.session.set_ghost_monsters(config.ghost_monsters);
        self.apply_settings();
        self.config = Some((file, config));
    }

    /// Saves the settings when they differ from what the file holds.
    #[cfg(not(target_arch = "wasm32"))]
    fn save_config(&mut self) {
        let current = crate::config::Config {
            settings: self.settings,
            redlink: self.redlink_settings.clone(),
            screen_blocks: self.renderer.screen_blocks(),
            gamma: self.renderer.gamma(),
            compatibility: self.compatibility,
            ghost_monsters: self.ghost_monsters,
        };
        let Some((file, saved)) = &mut self.config else { return };
        if *saved == current {
            return;
        }
        for [name, before, now] in current.changes(saved) {
            debug!(name, before, now, "setting changed");
        }
        if let Err(error) = file.save(&current) {
            warn!(path = %file.path().display(), %error, "could not save the configuration");
        }
        *saved = current;
    }

    fn apply_settings(&mut self) {
        self.session.apply_settings(self.settings, &self.redlink_settings);
        self.session.show_view_settings(
            self.renderer.screen_blocks(),
            self.renderer.gamma(),
        );
        self.renderer.set_field_of_view_degrees(
            self.redlink_settings.field_of_view_degrees,
        );
        self.renderer.set_stretch_sky(self.redlink_settings.stretch_sky);
        self.renderer.set_dynamic_sky(self.redlink_settings.dynamic_sky);
        let filter = self.redlink_settings.accessibility.color_blind_filter;
        if self.renderer.set_color_blind_filter(filter) {
            self.session.refresh_palette();
        }
    }

    fn finish_loading(
        &mut self,
        startup: Option<Startup>,
        flags: LaunchFlags,
        phases: &mut StartupPhases,
    ) -> Result<(), AppError> {
        // Melt from the screen shown while loading, not the one before it.
        if self.renderer.has_wipe_start() {
            self.renderer.capture_wipe_start();
        }
        self.session = Session::new(
            startup,
            flags.noclip,
            flags.measure_frames.enabled(),
            window_aspect(
                self.renderer.surface_size().width,
                self.renderer.surface_size().height,
            ),
            phases,
            &mut self.renderer,
        )?;
        self.session.set_ghost_monsters(self.ghost_monsters);
        self.session.set_compatibility_flags(self.compatibility);
        self.session
            .keep_did_secret(std::mem::take(&mut self.carried_did_secret));
        self.apply_settings();
        // Keys held or pressed on the screen before do nothing in the new
        // level. Source: `G_DoLoadLevel` clearing `gamekeydown`.
        self.input.clear_gameplay();
        self.renderer.set_screen_flash(ScreenFlash::default())?;
        self.loading = None;
        self.loading_for_new_game = false;
        self.loading_started_at = None;
        #[cfg(not(target_arch = "wasm32"))]
        self.announce_loaded_game();
        self.freeze = flags.freeze;
        #[cfg(not(target_arch = "wasm32"))]
        if self.session.has_scene() && self.focused {
            set_mouse_capture(&self.window, &mut self.input, true);
        }
        #[cfg(target_arch = "wasm32")]
        self.window.request_redraw();
        Ok(())
    }

    /// Shows the loading screen for a new game in `episode` from the next
    /// frame on, and returns whether its artwork is already composed.
    fn begin_loading(&mut self, episode: Option<u8>) -> Result<bool, AppError> {
        self.carried_did_secret = false;
        self.renderer.capture_wipe_start();
        // Hide the previous screen behind the loading artwork.
        self.renderer.set_screen_flash(ScreenFlash {
            color: [0.0, 0.0, 0.0],
            strength: 1.0,
        })?;
        self.renderer.set_screen_border_fill(None)?;
        self.session.reset_view_palette(&mut self.renderer)?;
        let mut loading = LoadingScreen::new();
        // Compose from the mounted resources, so no blank frame shows while
        // the loader mounts them again.
        let composed = match self.session.new_game_loading_art(episode) {
            Some(art) => loading.set_composition(&mut self.renderer, art)?,
            None => false,
        };
        self.loading = Some(loading);
        self.loading_for_new_game = true;
        self.loading_started_at = Some(Instant::now());
        self.window.request_redraw();
        Ok(composed)
    }

    fn begin_campaign_loading(&mut self) {
        self.renderer.capture_wipe_start();
        // Keep the intermission page visible while the next map is prepared.
        // The old runtime and renderer scene have already been released.
        self.loading_for_new_game = true;
        self.loading_started_at = Some(Instant::now());
        self.window.request_redraw();
    }

    /// Gives up a load that failed with `error`, and says so for a saved
    /// game.
    fn cancel_loading(&mut self, error: &AppError) {
        self.cancel_new_game_loading();
        #[cfg(target_arch = "wasm32")]
        let _ = error;
        #[cfg(not(target_arch = "wasm32"))]
        self.report_failed_load(error);
    }

    fn cancel_new_game_loading(&mut self) {
        self.renderer.set_wipe(None);
        if let Err(error) =
            self.renderer.set_screen_flash(ScreenFlash::default())
        {
            warn!(%error, "could not uncover the screen after loading");
        }
        self.loading = None;
        self.loading_for_new_game = false;
        self.loading_started_at = None;
        self.session.clear_map_loading_message();
        if let Err(error) = self.session.restore_screen_art(&mut self.renderer)
        {
            warn!(%error, "could not restore the screen pictures after loading");
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.focused && self.session.has_scene() {
            set_mouse_capture(&self.window, &mut self.input, true);
        }
        self.window.request_redraw();
    }
}

/// Launch options that shape the window session.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct LaunchFlags {
    pub(super) noclip: bool,
    pub(super) freeze: bool,
    pub(super) no_sound: bool,
    pub(super) no_sfx: bool,
    pub(super) no_music: bool,
    pub(super) renderer: RendererSelection,
    pub(super) measure_frames: FrameMeasurement,
    pub(super) double_escape_quits: bool,
}

/// Whether game tics run. Nothing else may stop them: see "Simulation never
/// stops" in `docs/engineering-standards.md`.
const fn simulation_runs(freeze: bool, menu_open: bool, melting: bool) -> bool {
    !freeze && !menu_open && !melting
}

/// Turns vsync on or off, warning when the surface keeps waiting for the
/// display refresh.
fn set_vsync(renderer: &mut Renderer<'_>, enabled: bool) {
    if !renderer.set_vsync(enabled) {
        warn!(
            "this surface waits for the display refresh, so frame times may \
             be capped at the refresh rate; with Mesa GL, set vblank_mode=0"
        );
    }
}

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
