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
    #[arg(long, value_name = "FILE")]
    pub(super) iwad: Option<PathBuf>,

    /// Mount one or more add-on files in the supplied order.
    #[arg(long, value_name = "FILE", num_args = 1.., action = ArgAction::Append)]
    pub(super) file: Vec<PathBuf>,

    /// Start on a map, expressed as MAP or EPISODE MAP.
    #[arg(long, value_name = "MAP", num_args = 1..=2)]
    pub(super) warp: Vec<String>,

    /// Select the starting skill level.
    #[arg(long, value_name = "1-5", value_parser = clap::value_parser!(u8).range(1..=5))]
    pub(super) skill: Option<u8>,

    /// Use a specific configuration file.
    #[arg(long, value_name = "FILE")]
    pub(super) config: Option<PathBuf>,

    /// Override the savegame directory.
    #[arg(long, value_name = "DIR")]
    pub(super) save_dir: Option<PathBuf>,

    /// Disable all audio output.
    #[arg(long)]
    pub(super) no_sound: bool,

    /// Disable music while retaining sound effects.
    #[arg(long)]
    pub(super) no_music: bool,

    /// Increase diagnostic output; may be repeated.
    #[arg(long, action = ArgAction::Count)]
    pub(super) verbose: u8,

    /// Load one or more DeHackEd patches in the supplied order.
    #[arg(long, value_name = "FILE", num_args = 1.., action = ArgAction::Append)]
    pub(super) deh: Vec<PathBuf>,

    /// Read additional launch arguments from a response file.
    #[arg(long, value_name = "FILE")]
    pub(super) response: Option<PathBuf>,

    /// Record a demo to a file.
    #[arg(long, value_name = "FILE")]
    pub(super) record: Option<PathBuf>,

    /// Play a demo file.
    #[arg(long, value_name = "FILE")]
    pub(super) play_demo: Option<PathBuf>,

    /// Load a savegame file.
    #[arg(long, value_name = "FILE")]
    pub(super) load_game: Option<PathBuf>,

    /// Start without monsters.
    #[arg(long)]
    pub(super) no_monsters: bool,

    /// Enable monster respawning.
    #[arg(long)]
    pub(super) respawn: bool,

    /// Enable fast-monster behavior.
    #[arg(long)]
    pub(super) fast: bool,

    /// Select a rendering backend (`auto`, `vulkan`, `gl`, `dx12` or `metal`).
    #[arg(
        long,
        value_name = "BACKEND",
        conflicts_with_all = ["inspect_map_geometry", "inspect_gpu"]
    )]
    pub(super) renderer: Option<RendererChoice>,

    /// Use free-flight camera controls instead of player collision.
    #[arg(long)]
    pub(super) noclip: bool,

    /// Make a second Escape press in the Doom menu quit instead of resume.
    #[arg(long, conflicts_with_all = ["inspect_iwad", "inspect_map_geometry", "inspect_gpu"])]
    pub(super) dev_double_escape_quits: bool,

    /// Keep a completed native loading screen visible for at least this many seconds.
    #[arg(
        long,
        value_name = "SECONDS",
        default_value_t = 0,
        conflicts_with_all = ["inspect_iwad", "inspect_map_geometry", "inspect_gpu"]
    )]
    pub(super) dev_loading_screen_min_seconds: u16,

    /// Cull scene clusters on the GPU and draw them indirectly, where supported.
    #[arg(long, conflicts_with_all = ["inspect_iwad", "inspect_map_geometry", "inspect_gpu"])]
    pub(super) dev_gpu_culling: bool,

    /// Also cull scene clusters hidden behind drawn depth, where supported.
    #[arg(long, conflicts_with_all = ["inspect_iwad", "inspect_map_geometry", "inspect_gpu"])]
    pub(super) dev_gpu_occlusion: bool,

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
            "deh",
            "response",
            "record",
            "play_demo",
            "load_game",
            "no_monsters",
            "respawn",
            "fast",
            "renderer",
            "noclip",
            "dev_double_escape_quits"
        ]
    )]
    pub(super) inspect_iwad: bool,

    /// Build map geometry and report diagnostics without presentation assets.
    #[arg(long, requires = "iwad", conflicts_with = "inspect_iwad")]
    pub(super) inspect_map_geometry: bool,

    /// Run the map's actors for this many tics without a player, report
    /// their states and movement, then exit.
    #[arg(
        long,
        value_name = "TICS",
        requires = "iwad",
        conflicts_with_all = ["inspect_iwad", "inspect_map_geometry", "inspect_gpu"]
    )]
    pub(super) inspect_actor_sim: Option<u32>,

    /// Print frame-time statistics every five seconds, with vsync off.
    #[arg(long, conflicts_with_all = ["inspect_iwad", "inspect_map_geometry"])]
    pub(super) frame_stats: bool,

    /// With --frame-stats, turn the view 45 degrees after each summary.
    #[arg(long, requires = "frame_stats")]
    pub(super) frame_stats_turn: bool,

    /// Report the graphics adapters available without a window, then exit.
    #[arg(long, conflicts_with_all = ["inspect_iwad", "inspect_map_geometry"])]
    pub(super) inspect_gpu: bool,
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
    pub(super) noclip: bool,
    pub(super) dev_double_escape_quits: bool,
    pub(super) dev_loading_screen_min_seconds: u16,
    pub(super) dev_gpu_culling: bool,
    pub(super) dev_gpu_occlusion: bool,
    pub(super) inspect_iwad: bool,
    pub(super) inspect_map_geometry: bool,
    pub(super) inspect_actor_sim: Option<u32>,
    pub(super) inspect_gpu: bool,
    pub(super) frame_stats: bool,
    pub(super) frame_stats_turn: bool,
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
            noclip: cli.noclip,
            dev_double_escape_quits: cli.dev_double_escape_quits,
            dev_loading_screen_min_seconds: cli.dev_loading_screen_min_seconds,
            dev_gpu_culling: cli.dev_gpu_culling,
            dev_gpu_occlusion: cli.dev_gpu_occlusion,
            inspect_iwad: cli.inspect_iwad,
            inspect_map_geometry: cli.inspect_map_geometry,
            inspect_actor_sim: cli.inspect_actor_sim,
            inspect_gpu: cli.inspect_gpu,
            frame_stats: cli.frame_stats,
            frame_stats_turn: cli.frame_stats_turn,
        }
    }
}

impl LaunchRequest {
    /// Whether the game opens at the title screen. As in the original, a
    /// map or skill starts a game at once; so does measuring frames, which
    /// needs a map.
    pub(super) fn starts_at_title(&self) -> bool {
        self.warp.is_empty() && self.skill.is_none() && !self.frame_stats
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
        report_option(self.respawn, "--respawn");
        report_option(self.fast, "--fast");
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
