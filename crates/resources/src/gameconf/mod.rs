//! What a `GAMECONF` lump says about the game its WAD is made for. Follows
//! the ID24 specification, version 0.99.2:
//! <https://github.com/doom-cross-port-collab/id24>.

use redlink_definitions::{CompatLevel, LumpName};
use serde_json::Value;
use tracing::{info, warn};

use crate::json_lump::{JsonLump, JsonLumpError};
use crate::translations::long_table_name;

#[cfg(test)]
mod tests;

/// The settings a WAD asks for in its `GAMECONF` lump: its main game, the
/// WADs it needs and the rules it was made for. What a WAD does not say is
/// [`None`] or empty.
///
/// ```
/// use redlink_definitions::CompatLevel;
/// use redlink_resources::{Executable, GameConf};
///
/// let lump = br#"{
///     "type": "gameconf", "version": "1.0.0", "metadata": {},
///     "data": {"iwad": "doom2.wad", "executable": "mbf21", "mode": null}
/// }"#;
/// let mut conf = GameConf::read("first.wad", lump);
/// assert_eq!(conf.iwad.as_deref(), Some("doom2.wad"));
/// assert_eq!(conf.executable.map(Executable::level), Some(CompatLevel::Mbf21));
///
/// // Of two WADs the later one counts, but the greater feature set.
/// let lump = br#"{
///     "type": "gameconf", "version": "1.0.0", "metadata": {},
///     "data": {"iwad": "tnt.wad", "executable": "boom2.02"}
/// }"#;
/// conf.add(GameConf::read("second.wad", lump));
/// assert_eq!(conf.iwad.as_deref(), Some("tnt.wad"));
/// assert_eq!(conf.executable, Some(Executable::Mbf21));
/// ```
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GameConf {
    /// The name of the mod.
    pub title: Option<String>,
    /// Who made it.
    pub author: Option<String>,
    /// What it is about.
    pub description: Option<String>,
    /// Its release, in words of its author.
    pub version: Option<String>,
    /// The file name of the main game.
    pub iwad: Option<String>,
    /// The file names of other WADs it needs, in the order they load.
    pub pwads: Vec<String>,
    /// The translation lumps for the colors of the players, at least four.
    pub player_translations: Vec<LumpName>,
    /// The translation lump that fits the pictures of the WADs before this
    /// one to its palette.
    pub wad_translation: Option<LumpName>,
    /// The feature set it needs.
    pub executable: Option<Executable>,
    /// The kind of game it runs as.
    pub mode: Option<GameMode>,
    /// Compatibility options, written as in an `OPTIONS` lump.
    pub options: String,
}

/// The feature sets that a `GAMECONF` lump can ask for. Each has everything of
/// those before it. See the [example](GameConf).
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Executable {
    /// `doom1.9`: the last releases for DOS.
    Doom19,
    /// `limitremoving`: without the original's limits.
    LimitRemoving,
    /// `bugfixed`: with bugs mended that change how demos play.
    BugFixed,
    /// `boom2.02`: Boom as it was released.
    Boom202,
    /// `complevel9`: what players mean by Boom-compatible.
    Complevel9,
    /// `mbf`: Marine's Best Friend.
    Mbf,
    /// `mbf21`: the MBF21 specification.
    Mbf21,
    /// `mbf21ex`: MBF21 with DSDHACKED.
    Mbf21Ex,
    /// `id24`: the ID24 specification.
    Id24,
}

impl Executable {
    const ALL: [(&'static str, Self); 9] = [
        ("doom1.9", Self::Doom19),
        ("limitremoving", Self::LimitRemoving),
        ("bugfixed", Self::BugFixed),
        ("boom2.02", Self::Boom202),
        ("complevel9", Self::Complevel9),
        ("mbf", Self::Mbf),
        ("mbf21", Self::Mbf21),
        ("mbf21ex", Self::Mbf21Ex),
        ("id24", Self::Id24),
    ];

    /// The compatibility level whose rules fit the feature set best.
    /// See the [example](GameConf).
    #[must_use]
    pub const fn level(self) -> CompatLevel {
        match self {
            Self::Doom19 | Self::LimitRemoving | Self::BugFixed => {
                CompatLevel::Doom19
            }
            Self::Boom202 | Self::Complevel9 => CompatLevel::Boom,
            Self::Mbf => CompatLevel::Mbf,
            Self::Mbf21 | Self::Mbf21Ex => CompatLevel::Mbf21,
            Self::Id24 => CompatLevel::Id24,
        }
    }
}

/// The kinds of game that a `GAMECONF` lump can name, the least first.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum GameMode {
    /// `registered`: Doom with three episodes.
    Registered,
    /// `retail`: Doom with four episodes.
    Retail,
    /// `commercial`: Doom II.
    Commercial,
}

impl GameMode {
    const ALL: [(&'static str, Self); 3] = [
        ("registered", Self::Registered),
        ("retail", Self::Retail),
        ("commercial", Self::Commercial),
    ];
}

impl GameConf {
    /// Reads a lump of the WAD called `source`. Logs what it cannot use, with
    /// the line, and leaves that out. See the [example](Self).
    #[must_use]
    pub fn read(source: &str, lump: &[u8]) -> Self {
        match Self::parse(lump) {
            Ok((conf, problems)) => {
                info!(
                    source,
                    title = conf.title,
                    executable = ?conf.executable,
                    "read a GAMECONF lump"
                );
                for problem in problems {
                    warn!(source, "GAMECONF: {problem}");
                }
                conf
            }
            Err(error) => {
                warn!(source, "ignoring a GAMECONF lump: {error}");
                Self::default()
            }
        }
    }

    /// Adds what a WAD loaded later says. It replaces what was said before,
    /// but WADs and options add up, and the greater feature set and game mode
    /// count. See the [example](Self).
    pub fn add(&mut self, later: Self) {
        replace(&mut self.title, later.title);
        replace(&mut self.author, later.author);
        replace(&mut self.description, later.description);
        replace(&mut self.version, later.version);
        replace(&mut self.iwad, later.iwad);
        self.pwads.extend(later.pwads);
        if !later.player_translations.is_empty() {
            self.player_translations = later.player_translations;
        }
        replace(&mut self.wad_translation, later.wad_translation);
        self.executable = self.executable.max(later.executable);
        self.mode = self.mode.max(later.mode);
        if !self.options.is_empty() && !later.options.is_empty() {
            self.options.push('\n');
        }
        self.options.push_str(&later.options);
    }

    /// The settings of a lump, and what is wrong with it.
    fn parse(lump: &[u8]) -> Result<(Self, Vec<String>), JsonLumpError> {
        let mut lump = JsonLump::read(lump, "gameconf", [1, 0, 0])?;
        let mut conf = Self::default();
        let mut problems = Vec::new();
        for (key, value) in std::mem::take(&mut lump.data) {
            // An empty value leaves things as other WADs have them.
            if value.is_null() || key == "comment" {
                continue;
            }
            if let Err(problem) = conf.set(&key, &value) {
                let line = lump.line_of(&key);
                problems.push(format!("line {line}: `{key}` {problem}"));
            }
        }
        Ok((conf, problems))
    }

    fn set(&mut self, key: &str, value: &Value) -> Result<(), &'static str> {
        match key {
            "title" => self.title = Some(text(value)?),
            "author" => self.author = Some(text(value)?),
            "description" => self.description = Some(text(value)?),
            "version" => self.version = Some(text(value)?),
            "iwad" => self.iwad = Some(file_name(value)?),
            "pwads" => self.pwads = list(value, file_name)?,
            "playertranslations" => {
                self.player_translations = Some(list(value, table_name)?)
                    .filter(|it| it.len() >= 4)
                    .ok_or("needs at least four names")?;
            }
            "wadtranslation" => {
                self.wad_translation = Some(table_name(value)?);
            }
            "executable" => {
                self.executable = Some(one_of(value, &Executable::ALL)?);
            }
            "mode" => self.mode = Some(one_of(value, &GameMode::ALL)?),
            "options" => self.options = text(value)?,
            _ => return Err("is not supported"),
        }
        Ok(())
    }
}

fn replace<T>(old: &mut Option<T>, new: Option<T>) {
    if new.is_some() {
        *old = new;
    }
}

fn text(value: &Value) -> Result<String, &'static str> {
    value.as_str().map(str::to_owned).ok_or("needs a text")
}

/// The name of a file without a folder.
fn file_name(value: &Value) -> Result<String, &'static str> {
    let name = text(value)?;
    if name.is_empty() || name.contains(['/', '\\', ':']) {
        return Err("needs file names without folders");
    }
    Ok(name)
}

fn lump_name(value: &Value) -> Result<LumpName, &'static str> {
    let name = LumpName::parse(&text(value)?);
    name.map_err(|_| "needs the names of lumps")
}

/// The name of a color table.
fn table_name(value: &Value) -> Result<LumpName, &'static str> {
    let long = value.as_str().and_then(long_table_name);
    long.map_or_else(|| lump_name(value), Ok)
}

fn list<T>(
    value: &Value,
    read: fn(&Value) -> Result<T, &'static str>,
) -> Result<Vec<T>, &'static str> {
    value.as_array().ok_or("needs a list")?.iter().map(read).collect()
}

fn one_of<T: Copy>(
    value: &Value,
    names: &[(&str, T)],
) -> Result<T, &'static str> {
    let name = text(value)?;
    names
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(&name))
        .map(|(_, it)| *it)
        .ok_or("has a value the specification does not know")
}
