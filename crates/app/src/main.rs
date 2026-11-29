#![forbid(unsafe_code)]

use std::ffi::OsString;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{ArgAction, Parser};
use redlink_render::{
    FrameStatus, NativeSurfaceTarget, RenderError, Renderer, SurfaceSize,
};
use redlink_resources::{
    LumpName, LumpNameError, MountId, Namespace, ResourceError, ResourceId,
    ResourceStore, RgbaImage,
};
use sdl3::event::{Event, WindowEvent};
use sdl3::keyboard::Keycode;
use thiserror::Error;
use tracing::{error, warn};
use tracing_subscriber::fmt::Subscriber;

#[derive(Debug, Parser)]
#[command(name = "redlink", version, about = "A modern Doom source port")]
struct Cli {
    /// Select the base-game IWAD.
    #[arg(long, value_name = "FILE")]
    iwad: Option<PathBuf>,

    /// Mount one or more add-on files in the supplied order.
    #[arg(long, value_name = "FILE", num_args = 1.., action = ArgAction::Append)]
    file: Vec<PathBuf>,

    /// Start on a map, expressed as MAP or EPISODE MAP.
    #[arg(long, value_name = "MAP", num_args = 1..=2)]
    warp: Vec<String>,

    /// Select the starting skill level.
    #[arg(long, value_name = "1-5", value_parser = clap::value_parser!(u8).range(1..=5))]
    skill: Option<u8>,

    /// Use a specific configuration file.
    #[arg(long, value_name = "FILE")]
    config: Option<PathBuf>,

    /// Override the savegame directory.
    #[arg(long, value_name = "DIR")]
    save_dir: Option<PathBuf>,

    /// Disable all audio output.
    #[arg(long)]
    no_sound: bool,

    /// Disable music while retaining sound effects.
    #[arg(long)]
    no_music: bool,

    /// Increase diagnostic output; may be repeated.
    #[arg(long, action = ArgAction::Count)]
    verbose: u8,

    /// Load one or more DeHackEd patches in the supplied order.
    #[arg(long, value_name = "FILE", num_args = 1.., action = ArgAction::Append)]
    deh: Vec<PathBuf>,

    /// Read additional launch arguments from a response file.
    #[arg(long, value_name = "FILE")]
    response: Option<PathBuf>,

    /// Record a demo to a file.
    #[arg(long, value_name = "FILE")]
    record: Option<PathBuf>,

    /// Play a demo file.
    #[arg(long, value_name = "FILE")]
    play_demo: Option<PathBuf>,

    /// Load a savegame file.
    #[arg(long, value_name = "FILE")]
    load_game: Option<PathBuf>,

    /// Start without monsters.
    #[arg(long)]
    no_monsters: bool,

    /// Enable monster respawning.
    #[arg(long)]
    respawn: bool,

    /// Enable fast-monster behavior.
    #[arg(long)]
    fast: bool,

    /// Select a rendering backend.
    #[arg(long, value_name = "BACKEND")]
    renderer: Option<String>,

    /// Parse, mount, and report the selected IWAD, then exit.
    #[arg(
        long,
        requires = "iwad",
        conflicts_with_all = [
            "file",
            "warp",
            "skill",
            "config",
            "save_dir",
            "no_sound",
            "no_music",
            "verbose",
            "deh",
            "response",
            "record",
            "play_demo",
            "load_game",
            "no_monsters",
            "respawn",
            "fast",
            "renderer"
        ]
    )]
    inspect_iwad: bool,
}

#[derive(Debug)]
struct LaunchRequest {
    iwad: Option<PathBuf>,
    files: Vec<PathBuf>,
    warp: Vec<String>,
    skill: Option<u8>,
    config: Option<PathBuf>,
    save_dir: Option<PathBuf>,
    no_sound: bool,
    no_music: bool,
    verbosity: u8,
    deh: Vec<PathBuf>,
    response: Option<PathBuf>,
    record: Option<PathBuf>,
    play_demo: Option<PathBuf>,
    load_game: Option<PathBuf>,
    no_monsters: bool,
    respawn: bool,
    fast: bool,
    renderer: Option<String>,
    inspect_iwad: bool,
}

impl From<Cli> for LaunchRequest {
    fn from(cli: Cli) -> Self {
        Self {
            iwad: cli.iwad,
            files: cli.file,
            warp: cli.warp,
            skill: cli.skill,
            config: cli.config,
            save_dir: cli.save_dir,
            no_sound: cli.no_sound,
            no_music: cli.no_music,
            verbosity: cli.verbose,
            deh: cli.deh,
            response: cli.response,
            record: cli.record,
            play_demo: cli.play_demo,
            load_game: cli.load_game,
            no_monsters: cli.no_monsters,
            respawn: cli.respawn,
            fast: cli.fast,
            renderer: cli.renderer,
            inspect_iwad: cli.inspect_iwad,
        }
    }
}

impl LaunchRequest {
    fn report_placeholders(&self) {
        report_option(!self.warp.is_empty(), "--warp");
        report_option(self.skill.is_some(), "--skill");
        report_option(self.config.is_some(), "--config");
        report_option(self.save_dir.is_some(), "--save-dir");
        report_option(self.no_sound, "--no-sound");
        report_option(self.no_music, "--no-music");
        report_option(self.verbosity > 0, "--verbose");
        report_count(self.deh.len(), "--deh");
        report_option(self.response.is_some(), "--response");
        report_option(self.record.is_some(), "--record");
        report_option(self.play_demo.is_some(), "--play-demo");
        report_option(self.load_game.is_some(), "--load-game");
        report_option(self.no_monsters, "--no-monsters");
        report_option(self.respawn, "--respawn");
        report_option(self.fast, "--fast");
        report_option(self.renderer.is_some(), "--renderer");
    }
}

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
    #[error("required IWAD resource {0} is missing")]
    MissingStartupResource(&'static str),
    #[error("PLAYPAL contains no palettes")]
    EmptyPaletteSet,
    #[error("Redlink's built-in lump name is invalid: {0}")]
    InvalidBuiltInLumpName(#[from] LumpNameError),
    #[error("could not write IWAD report: {0}")]
    ReportOutput(#[from] io::Error),
    #[error("could not {operation}: {message}")]
    Platform { operation: &'static str, message: String },
    #[error(transparent)]
    Render(#[from] RenderError),
}

fn run(request: LaunchRequest) -> Result<(), AppError> {
    if request.inspect_iwad {
        return inspect_iwad(&request);
    }

    let startup_image = load_startup_image(&request)?;
    if request.iwad.is_none() {
        report_count(request.files.len(), "--file");
    }
    request.report_placeholders();
    run_window(startup_image.as_ref())
}

fn load_startup_image(
    request: &LaunchRequest,
) -> Result<Option<RgbaImage>, AppError> {
    let Some(iwad) = request.iwad.as_deref() else {
        return Ok(None);
    };

    let mut resources = ResourceStore::new();
    resources.mount_wad_path(iwad)?;
    for file in &request.files {
        resources.mount_wad_path(file)?;
    }
    decode_startup_image(&resources).map(Some)
}

fn decode_startup_image(
    resources: &ResourceStore,
) -> Result<RgbaImage, AppError> {
    let palette_id = required_global_resource(resources, "PLAYPAL")?;
    let picture_id = required_global_resource(resources, "TITLEPIC")?;
    let palettes = resources.decode_palette_set(palette_id)?;
    let palette =
        palettes.palettes().first().ok_or(AppError::EmptyPaletteSet)?;
    Ok(resources.decode_picture(picture_id)?.to_rgba(palette))
}

fn required_global_resource(
    resources: &ResourceStore,
    name: &'static str,
) -> Result<ResourceId, AppError> {
    let name_value = LumpName::parse(name)?;
    resources
        .find(Namespace::Global, name_value)
        .ok_or(AppError::MissingStartupResource(name))
}

fn run_window(image: Option<&RgbaImage>) -> Result<(), AppError> {
    let sdl = sdl3::init()
        .map_err(|error| platform_error("initialize SDL", error))?;
    let video = sdl
        .video()
        .map_err(|error| platform_error("initialize SDL video", error))?;
    let window = video
        .window("Redlink", 1280, 720)
        .position_centered()
        .resizable()
        .high_pixel_density()
        .metal_view()
        .build()
        .map_err(|error| platform_error("create the Redlink window", error))?;
    let mut event_pump = sdl
        .event_pump()
        .map_err(|error| platform_error("create the SDL event pump", error))?;
    let (width, height) = window.size_in_pixels();
    let target =
        NativeSurfaceTarget::from_window(&window).map_err(RenderError::from)?;
    let mut renderer = Renderer::new(target, SurfaceSize::new(width, height))?;
    if let Some(image) = image {
        renderer.set_image_rgba(
            u32::from(image.width),
            u32::from(image.height),
            &image.pixels,
        )?;
    }

    'running: loop {
        for event in event_pump.poll_iter() {
            match event {
                Event::Quit { .. } => break 'running,
                Event::KeyDown {
                    keycode: Some(Keycode::Escape),
                    repeat: false,
                    ..
                } => break 'running,
                Event::Window {
                    window_id,
                    win_event: WindowEvent::CloseRequested,
                    ..
                } if window_id == window.id() => break 'running,
                Event::Window {
                    window_id,
                    win_event:
                        WindowEvent::PixelSizeChanged(_, _)
                        | WindowEvent::Resized(_, _)
                        | WindowEvent::Maximized
                        | WindowEvent::Restored,
                    ..
                } if window_id == window.id() => {
                    let (width, height) = window.size_in_pixels();
                    renderer.resize(SurfaceSize::new(width, height));
                }
                _ => {}
            }
        }

        if renderer.draw()? == FrameStatus::Lost {
            let target = NativeSurfaceTarget::from_window(&window)
                .map_err(RenderError::from)?;
            renderer.recreate_surface(target)?;
        }
    }

    Ok(())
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

fn report_option(requested: bool, option: &'static str) {
    if requested {
        warn!(option, "launch option is not implemented yet");
    }
}

fn report_count(count: usize, option: &'static str) {
    if count > 0 {
        warn!(option, count, "launch option is not implemented yet");
    }
}

fn normalize_legacy_args(
    arguments: impl IntoIterator<Item = OsString>,
) -> impl Iterator<Item = OsString> {
    arguments.into_iter().map(|argument| {
        let normalized = match argument.to_str() {
            Some("-iwad") => "--iwad",
            Some("-file") => "--file",
            Some("-warp") => "--warp",
            Some("-skill") => "--skill",
            Some("-config") => "--config",
            Some("-savedir") => "--save-dir",
            Some("-nosound") => "--no-sound",
            Some("-nomusic") => "--no-music",
            Some("-deh") => "--deh",
            Some("-response") => "--response",
            Some("-record") => "--record",
            Some("-playdemo") => "--play-demo",
            Some("-loadgame") => "--load-game",
            Some("-nomonsters") => "--no-monsters",
            Some("-respawn") => "--respawn",
            Some("-fast") => "--fast",
            Some("-renderer") => "--renderer",
            _ => return argument,
        };
        OsString::from(normalized)
    })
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
