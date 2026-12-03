#![forbid(unsafe_code)]

mod automap;
mod cli;
mod controls;
mod events;
mod frame_stats;
mod frame_value;
mod scene_upload;
mod screen;
mod session;
mod startup;

use std::io::{self, Write};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use clap::Parser;
use cli::{Cli, LaunchRequest, normalize_legacy_args, report_count};
use controls::InputState;
use events::{focus_changed, handle_key, set_mouse_capture};
use frame_stats::{FrameStats, StartupPhases};
use redlink_engine::{PlayerSpawnError, RuntimeMapError, SceneError};
use redlink_render::{
    AdapterProbe, FrameStatus, RenderError, Renderer, SurfaceSize,
    probe_adapters,
};
use redlink_resources::{LumpNameError, MountId, ResourceError, ResourceStore};
use session::Session;
use startup::{StartupScene, load_startup_scene};
use thiserror::Error;
use tracing::{error, info, warn};
use tracing_subscriber::fmt::Subscriber;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{DeviceEvent, DeviceId, ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

#[derive(Debug, Error)]
enum AppError {
    #[error(transparent)]
    Resource(#[from] ResourceError),
    #[error("--inspect-iwad requires an IWAD path")]
    MissingIwad,
    #[error("the newly mounted IWAD is unavailable in the resource store")]
    MountedIwadUnavailable,
    #[error("resource metadata is unavailable for directory entry {0}")]
    ResourceMetadataUnavailable(usize),
    #[error("the selected map {0} is not present in the mounted WADs")]
    MissingMap(String),
    #[error("required IWAD resource {0} is missing")]
    MissingStartupResource(&'static str),
    #[error("PLAYPAL contains no palettes")]
    EmptyPaletteSet,
    #[error("--warp accepts one map value or an episode and map pair")]
    InvalidWarpArity,
    #[error("Redlink's built-in lump name is invalid: {0}")]
    InvalidBuiltInLumpName(#[from] LumpNameError),
    #[error("could not write IWAD report: {0}")]
    ReportOutput(#[from] io::Error),
    #[error("could not {operation}: {message}")]
    Platform { operation: &'static str, message: String },
    #[error(transparent)]
    Render(#[from] RenderError),
    #[error(transparent)]
    Scene(#[from] SceneError),
    #[error(transparent)]
    RuntimeMap(#[from] RuntimeMapError),
    #[error("player-one start is not usable: {0:?}")]
    PlayerSpawn(PlayerSpawnError),
    #[error("map has too many sectors for the renderer's plane-height table")]
    TooManyRenderPlanes,
    #[error("COLORMAP has too many tables for the renderer")]
    TooManyColormaps,
}

fn run(request: LaunchRequest) -> Result<(), AppError> {
    if request.inspect_gpu {
        let backends = std::env::var("WGPU_BACKEND").ok();
        return write_gpu_report(
            &probe_adapters(),
            backends.as_deref(),
            io::stdout().lock(),
        );
    }
    if request.inspect_iwad {
        return inspect_iwad(&request);
    }
    let mut phases = StartupPhases::new(Instant::now());
    if request.inspect_map_geometry {
        load_startup_scene(&request, &mut phases)?;
        return Ok(());
    }

    let startup_scene = load_startup_scene(&request, &mut phases)?;
    if request.iwad.is_none() {
        report_count(request.files.len(), "--file");
    }
    request.report_placeholders();
    run_window(startup_scene, request.noclip, request.frame_stats, phases)
}

fn run_window(
    startup: Option<StartupScene>,
    noclip: bool,
    measure_frames: bool,
    phases: StartupPhases,
) -> Result<(), AppError> {
    let event_loop = EventLoop::new().map_err(|error| {
        platform_error("create the platform event loop", error)
    })?;
    let mut handler = WindowLoop {
        startup: Some((startup, phases)),
        noclip,
        measure_frames,
        session: None,
        error: None,
    };
    event_loop.run_app(&mut handler).map_err(|error| {
        platform_error("run the platform event loop", error)
    })?;
    handler.error.map_or(Ok(()), Err)
}

struct WindowLoop {
    startup: Option<(Option<StartupScene>, StartupPhases)>,
    noclip: bool,
    measure_frames: bool,
    session: Option<WindowSession>,
    error: Option<AppError>,
}

impl ApplicationHandler for WindowLoop {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if let Some((startup, phases)) = self.startup.take() {
            match WindowSession::new(
                event_loop,
                startup,
                self.noclip,
                self.measure_frames,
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
    input: InputState,
    focused: bool,
    last_frame: Instant,
    retry_at: Option<Instant>,
    frame_stats: Option<FrameStats>,
    visibility_samples: u64,
}

impl WindowSession {
    fn new(
        event_loop: &ActiveEventLoop,
        startup: Option<StartupScene>,
        noclip: bool,
        measure_frames: bool,
        mut phases: StartupPhases,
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
        let mut renderer = Renderer::new(
            Arc::clone(&window),
            event_loop.owned_display_handle(),
            SurfaceSize::new(size.width, size.height),
        )?;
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
        let focused = window.has_focus();
        let mut input = InputState {
            resume_capture: session.has_scene() && !focused,
            ..InputState::default()
        };
        if session.has_scene() && focused {
            set_mouse_capture(&window, &mut input, true);
        }
        Ok(Self {
            window,
            renderer,
            session,
            input,
            focused,
            frame_stats,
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
            WindowEvent::MouseInput {
                state: ElementState::Pressed, ..
            } if self.session.has_scene() && !self.input.mouse_captured => {
                set_mouse_capture(&self.window, &mut self.input, true);
            }
            WindowEvent::KeyboardInput { event, is_synthetic, .. } => {
                return Ok(handle_key(
                    &self.window,
                    &mut self.input,
                    self.session.automap.as_mut(),
                    event,
                    is_synthetic,
                ));
            }
            _ => {}
        }
        Ok(false)
    }

    fn draw(&mut self) -> Result<(), AppError> {
        let now = Instant::now();
        let frame_time = now.duration_since(self.last_frame);
        self.last_frame = now;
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
        let size = self.window.inner_size();
        self.session.update(
            &mut self.input,
            frame_time.as_secs_f32().min(0.1),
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

fn inspect_iwad(request: &LaunchRequest) -> Result<(), AppError> {
    let path = request.iwad.as_deref().ok_or(AppError::MissingIwad)?;
    let mut resources = ResourceStore::new();
    let mount = resources.mount_wad_path(path)?;
    let stdout = io::stdout();
    let mut output = stdout.lock();
    write_resource_report(&resources, mount, &mut output)
}

/// Writes the adapters a headless probe finds and the automatic choice.
fn write_gpu_report(
    probe: &AdapterProbe,
    backends: Option<&str>,
    mut output: impl Write,
) -> Result<(), AppError> {
    writeln!(
        output,
        "Graphics adapters (WGPU_BACKEND={}):",
        backends.unwrap_or("unset")
    )?;
    if probe.adapters.is_empty() {
        writeln!(output, "  none found")?;
    }
    for (index, adapter) in probe.adapters.iter().enumerate() {
        writeln!(output, "  [{index}] {adapter}")?;
    }
    match probe.selected {
        Some(index) => writeln!(output, "Automatic selection: [{index}]")?,
        None => writeln!(output, "Automatic selection: no usable adapter")?,
    }
    writeln!(
        output,
        "A window surface can narrow the choice; the game logs its adapter."
    )?;
    Ok(())
}

fn write_resource_report(
    resources: &ResourceStore,
    mount: MountId,
    mut output: impl Write,
) -> Result<(), AppError> {
    let source = resources
        .mount_source(mount)
        .ok_or(AppError::MountedIwadUnavailable)?;
    let kind =
        resources.mount_kind(mount).ok_or(AppError::MountedIwadUnavailable)?;
    let entries = resources
        .mount_entries(mount)
        .ok_or(AppError::MountedIwadUnavailable)?;
    let entry_count = entries.len();

    writeln!(output, "Redlink IWAD resource report")?;
    writeln!(output, "source\t{source:?}")?;
    writeln!(output, "kind\t{kind:?}")?;
    writeln!(output, "entries\t{entry_count}")?;
    writeln!(output, "index\tnamespace\tname\toriginal_name\tbytes")?;

    for id in entries {
        let entry = id.entry();
        let info = resources
            .info(id)
            .ok_or(AppError::ResourceMetadataUnavailable(entry))?;
        let original_name = resources
            .original_name(id)
            .ok_or(AppError::ResourceMetadataUnavailable(entry))?;
        writeln!(
            output,
            "{}\t{:?}\t{:?}\t{:?}\t{}",
            entry,
            info.namespace,
            info.name.as_str(),
            original_name,
            info.length
        )?;
    }
    Ok(())
}

fn main() -> ExitCode {
    if Subscriber::builder()
        .with_max_level(tracing::Level::WARN)
        .without_time()
        .with_target(false)
        .try_init()
        .is_err()
    {
        eprintln!("could not initialize diagnostics");
        return ExitCode::FAILURE;
    }

    let arguments = normalize_legacy_args(std::env::args_os());
    let cli = match Cli::try_parse_from(arguments) {
        Ok(cli) => cli,
        Err(error) => {
            if error.print().is_err() {
                eprintln!("could not print command-line error");
            }
            return ExitCode::FAILURE;
        }
    };

    match run(LaunchRequest::from(cli)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(run_error) => {
            error!(error = %run_error, "Redlink could not complete the request");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests;
