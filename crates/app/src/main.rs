use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{ArgAction, Parser};
use tracing::warn;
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
        }
    }
}

impl LaunchRequest {
    fn report_placeholders(&self) {
        report_option(self.iwad.is_some(), "--iwad");
        report_count(self.files.len(), "--file");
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
        warn!("game startup is not implemented yet");
    }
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

    LaunchRequest::from(cli).report_placeholders();
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(arguments: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(normalize_legacy_args(
            arguments.iter().map(OsString::from),
        ))
    }

    #[test]
    fn accepts_familiar_doom_spellings_and_preserves_file_order() {
        let cli = parse(&[
            "redlink",
            "-iwad",
            "doom2.wad",
            "-file",
            "first.wad",
            "second.wad",
            "-warp",
            "12",
            "-skill",
            "4",
        ])
        .unwrap();

        assert_eq!(cli.iwad, Some(PathBuf::from("doom2.wad")));
        assert_eq!(
            cli.file,
            [PathBuf::from("first.wad"), PathBuf::from("second.wad")]
        );
        assert_eq!(cli.warp, ["12"]);
        assert_eq!(cli.skill, Some(4));
    }

    #[test]
    fn rejects_skill_outside_the_classic_range() {
        let error = parse(&["redlink", "--skill", "6"]).unwrap_err();
        assert_eq!(error.kind(), clap::error::ErrorKind::ValueValidation);
    }

    #[test]
    fn rejects_unknown_legacy_options() {
        let error = parse(&["redlink", "-unknown"]).unwrap_err();
        assert_eq!(error.kind(), clap::error::ErrorKind::UnknownArgument);
    }
}
