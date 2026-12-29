//! What a WAD may say about its maps: the keys of `UMAPINFO` entries.

use crate::LumpName;

/// What a WAD says about one map, from its `UMAPINFO` entry. Whatever it
/// leaves out is as in the original.
///
/// ```
/// use redlink_definitions::{GameDefinitions, LumpName, MapEntry};
///
/// let mut game = GameDefinitions::builtin().clone();
/// let next = Some(LumpName::parse("MAP31")?);
/// game.replace_map_entry(
///     LumpName::parse("MAP30")?,
///     MapEntry { next, ..MapEntry::default() },
/// );
/// assert_eq!(game.map_entry("map30").and_then(|it| it.next), next);
/// assert_eq!(game.map_entry("MAP01"), None);
/// # Ok::<(), redlink_definitions::LumpNameError>(())
/// ```
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MapEntry {
    /// The name of the map. Source: `levelname`.
    pub title: Option<String>,
    /// What stands before the title in the automap instead of the map's lump
    /// name. Source: `label`.
    pub label: Option<Setting<String>>,
    /// Who made the map. Source: `author`.
    pub author: Option<String>,
    /// The picture of the title on the screens between maps. Source:
    /// `levelpic`.
    pub title_picture: Option<LumpName>,
    /// The map the normal exit leads to. Source: `next`.
    pub next: Option<LumpName>,
    /// The map the secret exit leads to. Source: `nextsecret`.
    pub next_secret: Option<LumpName>,
    /// The texture of the sky. Source: `skytexture`.
    pub sky: Option<LumpName>,
    /// The song. Source: `music`.
    pub music: Option<LumpName>,
    /// The picture behind the tallies. Source: `exitpic`.
    pub exit_picture: Option<LumpName>,
    /// The picture behind the page that names this map as the next. Source:
    /// `enterpic`.
    pub enter_picture: Option<LumpName>,
    /// The par time. Source: `partime`.
    pub par_seconds: Option<u16>,
    /// How the game ends after the normal exit. Source: the last of the keys
    /// that start with `end`; [`Setting::Cleared`] if it is `false`.
    pub ending: Option<Setting<Ending>>,
    /// The palette of the ending's picture. Source: `endpalette`.
    pub ending_palette: Option<LumpName>,
    /// Whether to leave out the tallies before an ending. Source:
    /// `nointermission`.
    pub no_intermission: Option<bool>,
    /// The story after the normal exit. Source: `intertext`.
    pub story: Option<Setting<String>>,
    /// The story after the secret exit. Source: `intertextsecret`.
    pub secret_story: Option<Setting<String>>,
    /// The flat or picture behind the stories. Source: `interbackdrop`.
    pub story_backdrop: Option<LumpName>,
    /// The song of the stories. Source: `intermusic`.
    pub story_music: Option<LumpName>,
    /// Whether the menu loses the episodes listed before this map's. Source:
    /// `episode = clear`.
    pub clears_episodes: bool,
    /// The episodes that start with this map. Source: `episode`.
    pub episodes: Vec<MapEpisode>,
    /// Whether the player may jump. Source: `jumping`.
    pub jumping: Option<Permission>,
    /// Whether the player may crouch. Source: `crouching`.
    pub crouching: Option<Permission>,
    /// Whether the player may aim up and down. Source: `freeaim`.
    pub free_aim: Option<Permission>,
}

impl MapEntry {
    /// The story after an exit: [`Setting::Cleared`] for none at all, and
    /// `None` to keep the original's.
    ///
    /// ```
    /// use redlink_definitions::{MapEntry, Setting};
    ///
    /// let story = Some(Setting::Given("The end.".to_owned()));
    /// let entry = MapEntry { story, ..MapEntry::default() };
    /// assert_eq!(entry.story_after(false), Some(Setting::Given("The end.")));
    /// assert_eq!(entry.story_after(true), None);
    /// ```
    #[must_use]
    pub fn story_after(&self, secret_exit: bool) -> Option<Setting<&str>> {
        let story = if secret_exit { &self.secret_story } else { &self.story };
        Some(match story.as_ref()? {
            Setting::Given(text) if !text.is_empty() => Setting::Given(text),
            _ => Setting::Cleared,
        })
    }
}

/// A value, or the wish to have none, not even the original's. See the
/// [example](MapEntry).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Setting<T> {
    /// Nothing at all.
    Cleared,
    /// This instead of the original's.
    Given(T),
}

/// How the game ends. See the [example](MapEntry).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Ending {
    /// As the original ends the episode. Source: `endgame`.
    Classic,
    /// With this picture. Source: `endpic`.
    Picture(LumpName),
    /// With the bunny's page scrolling by. Source: `endbunny`.
    Bunny,
    /// With the monsters called one by one. Source: `endcast`.
    CastCall,
    /// With Heretic's demon scrolling by. Source: `enddemon`.
    Demon,
}

/// One row of the New Game menu. See the [example](MapEntry).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MapEpisode {
    /// The picture of its name.
    pub picture: LumpName,
    /// The name, for a menu without pictures.
    pub name: String,
    /// The key that selects it.
    pub key: Option<char>,
}

/// Whether a map lets the player do something. See the
/// [example](MapEntry).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Permission {
    /// The map forbids it.
    Disallow,
    /// The player's own settings decide.
    Allow,
    /// The map cannot be played without it.
    Require,
}
