//! Launch options: the command line, legacy Doom spellings and the
//! request the application runs.

use std::ffi::OsString;
use std::path::PathBuf;

use clap::{ArgAction, Parser, ValueEnum};
use tracing::warn;

#[derive(Debug, Parser)]
#[command(name = "redlink", version, about = "A modern Doom source port")]
pub(super) struct Cli {
    /// Select the base-game IWAD.
    #[arg(long, global = true, value_name = "FILE")]
    pub(super) iwad: Option<PathBuf>,

    /// Mount one or more add-on files in the supplied order.
    #[arg(long, global = true, value_name = "FILE", num_args = 1.., action = ArgAction::Append)]
    pub(super) file: Vec<PathBuf>,

    /// Start on a map, expressed as MAP or EPISODE MAP.
    #[arg(long, global = true, value_name = "MAP", num_args = 1..=2)]
    pub(super) warp: Vec<String>,

    /// Select the starting skill level.
    #[arg(long, global = true, value_name = "1-5", value_parser = clap::value_parser!(u8).range(1..=5))]
    pub(super) skill: Option<u8>,

    /// Use a specific configuration file.
    #[arg(long, global = true, value_name = "FILE")]
    pub(super) config: Option<PathBuf>,

    /// Override the savegame directory.
    #[arg(long, global = true, value_name = "DIR")]
    pub(super) save_dir: Option<PathBuf>,

    /// Disable all audio output.
    #[arg(long, global = true)]
    pub(super) no_sound: bool,

    /// Disable music while retaining sound effects.
    #[arg(long, global = true)]
    pub(super) no_music: bool,

    /// Increase diagnostic output; may be repeated.
    #[arg(long, global = true, action = ArgAction::Count)]
    pub(super) verbose: u8,

    /// Load one or more DeHackEd patches in the supplied order.
    #[arg(long, global = true, value_name = "FILE", num_args = 1.., action = ArgAction::Append)]
    pub(super) deh: Vec<PathBuf>,

    /// Read additional launch arguments from a response file.
    #[arg(long, global = true, value_name = "FILE")]
    pub(super) response: Option<PathBuf>,

    /// Record a demo to a file.
    #[arg(long, global = true, value_name = "FILE")]
    pub(super) record: Option<PathBuf>,

    /// Play a demo file.
    #[arg(long, global = true, value_name = "FILE")]
    pub(super) play_demo: Option<PathBuf>,

    /// Load a savegame file.
    #[arg(long, global = true, value_name = "FILE")]
    pub(super) load_game: Option<PathBuf>,

    /// Start without monsters.
    #[arg(long, global = true)]
    pub(super) no_monsters: bool,

    /// Enable monster respawning.
    #[arg(long, global = true)]
    pub(super) respawn: bool,

    /// Enable fast-monster behavior.
    #[arg(long, global = true)]
    pub(super) fast: bool,

    /// Select a rendering backend (`auto`, `vulkan`, `gl`, `dx12` or `metal`).
    #[arg(long, global = true, value_name = "BACKEND")]
    pub(super) renderer: Option<RendererChoice>,

    #[cfg(feature = "devtools")]
    #[command(flatten)]
    pub(super) dev_switches: DevSwitches,

    #[cfg(feature = "devtools")]
    #[command(subcommand)]
    pub(super) command: Option<Command>,
}

/// Commands other than playing.
#[cfg(feature = "devtools")]
#[derive(Debug, clap::Subcommand)]
pub(super) enum Command {
    /// Run a developer tool.
    #[command(subcommand)]
    Dev(redlink_devtools::DevCommand),
}

/// Developer switches that change how the game runs.
#[derive(Clone, Copy, Debug, Default, clap::Args)]
pub(super) struct DevSwitches {
    /// Use free-flight camera controls instead of player collision.
    #[arg(long, global = true)]
    pub(super) dev_free_flight: bool,

    /// Make a second Escape press in the Doom menu quit instead of resume.
    #[arg(long, global = true)]
    pub(super) dev_double_escape_quits: bool,

    /// Keep a completed native loading screen visible for at least this many seconds.
    #[arg(long, global = true, value_name = "SECONDS", default_value_t = 0)]
    pub(super) dev_loading_screen_min_seconds: u16,

    /// Cull scene clusters on the GPU and draw them indirectly, where supported.
    #[arg(long, global = true)]
    pub(super) dev_gpu_culling: bool,

    /// Also cull scene clusters hidden behind drawn depth, where supported.
    #[arg(long, global = true)]
    pub(super) dev_gpu_occlusion: bool,
}

#[derive(Clone, Debug)]
pub(super) struct LaunchRequest {
    pub(super) iwad: Option<PathBuf>,
    pub(super) files: Vec<PathBuf>,
    pub(super) warp: Vec<String>,
    pub(super) skill: Option<u8>,
    pub(super) config: Option<PathBuf>,
    pub(super) save_dir: Option<PathBuf>,
    pub(super) no_sound: bool,
    pub(super) no_music: bool,
    pub(super) deh: Vec<PathBuf>,
    pub(super) response: Option<PathBuf>,
    pub(super) record: Option<PathBuf>,
    pub(super) play_demo: Option<PathBuf>,
    pub(super) load_game: Option<PathBuf>,
    pub(super) no_monsters: bool,
    pub(super) respawn: bool,
    pub(super) fast: bool,
    pub(super) renderer: Option<RendererChoice>,
    /// Without the `devtools` feature, every switch is off.
    pub(super) dev_switches: DevSwitches,
    #[cfg(feature = "devtools")]
    pub(super) dev_command: Option<redlink_devtools::DevCommand>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
pub(super) enum RendererChoice {
    Auto,
    Vulkan,
    Gl,
    Dx12,
    Metal,
}

impl RendererChoice {
    pub(super) const fn selection(self) -> redlink_render::RendererSelection {
        match self {
            Self::Auto => redlink_render::RendererSelection::Auto,
            Self::Vulkan => redlink_render::RendererSelection::Vulkan,
            Self::Gl => redlink_render::RendererSelection::Gl,
            Self::Dx12 => redlink_render::RendererSelection::Dx12,
            Self::Metal => redlink_render::RendererSelection::Metal,
        }
    }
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
            deh: cli.deh,
            response: cli.response,
            record: cli.record,
            play_demo: cli.play_demo,
            load_game: cli.load_game,
            no_monsters: cli.no_monsters,
            respawn: cli.respawn,
            fast: cli.fast,
            renderer: cli.renderer,
            #[cfg(feature = "devtools")]
            dev_switches: cli.dev_switches,
            #[cfg(not(feature = "devtools"))]
            dev_switches: DevSwitches::default(),
            #[cfg(feature = "devtools")]
            dev_command: cli.command.map(|Command::Dev(command)| command),
        }
    }
}

impl LaunchRequest {
    /// Whether the game opens at the title screen. As in the original, a
    /// map or skill starts a game at once; so does measuring frames, which
    /// needs a map.
    pub(super) fn starts_at_title(&self) -> bool {
        self.warp.is_empty() && self.skill.is_none() && !self.measures_frames()
    }

    /// Whether `redlink dev frame-stats` measures this game's frames.
    pub(super) fn measures_frames(&self) -> bool {
        #[cfg(feature = "devtools")]
        if let Some(redlink_devtools::DevCommand::FrameStats { .. }) =
            self.dev_command
        {
            return true;
        }
        false
    }

    pub(super) fn level_options(&self) -> redlink_engine::LevelOptions {
        redlink_engine::LevelOptions {
            skill: redlink_engine::SkillLevel::from_number(
                self.skill.unwrap_or(3),
            ),
            no_monsters: self.no_monsters,
            fast: self.fast,
            respawn: self.respawn,
        }
    }

    pub(super) fn report_placeholders(&self) {
        report_option(self.config.is_some(), "--config");
        report_option(self.save_dir.is_some(), "--save-dir");
        report_option(self.no_sound, "--no-sound");
        report_option(self.no_music, "--no-music");
        report_count(self.deh.len(), "--deh");
        report_option(self.response.is_some(), "--response");
        report_option(self.record.is_some(), "--record");
        report_option(self.play_demo.is_some(), "--play-demo");
        report_option(self.load_game.is_some(), "--load-game");
    }
}

fn report_option(requested: bool, option: &'static str) {
    if requested {
        warn!(option, "launch option is not implemented yet");
    }
}

pub(super) fn report_count(count: usize, option: &'static str) {
    if count > 0 {
        warn!(option, count, "launch option is not implemented yet");
    }
}

pub(super) fn normalize_legacy_args(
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
