//! What a WAD may say about its maps: the keys of `UMAPINFO` entries.

use crate::LumpName;
use crate::finale_definitions::FinaleDefinition;
use crate::game_definitions::thing_number_by_name;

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
/// assert_eq!(game.map_entries().count(), 1);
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
    /// The lump of an animated page behind the tallies, which goes before
    /// `exit_picture`. Source: ID24's `exitanim`.
    pub exit_animation: Option<LumpName>,
    /// The same for the page that names this map as the next. Source: ID24's
    /// `enteranim`.
    pub enter_animation: Option<LumpName>,
    /// The par time. Source: `partime`.
    pub par_seconds: Option<u16>,
    /// How the game ends after the normal exit. Source: the last of the keys
    /// that start with `end`; [`Setting::Cleared`] if it is `false`.
    pub ending: Option<Setting<Ending>>,
    /// The lump of an ending of the WAD's own, which goes before `ending`.
    /// Source: ID24's `endfinale`.
    pub finale: Option<LumpName>,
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
    /// What the deaths of bosses start instead of what the original has on
    /// this map; empty for nothing. Source: `bossaction`.
    pub boss_actions: Option<Vec<BossAction>>,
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
    /// As a WAD defines it. Source: ID24's `endfinale`.
    Own(&'static FinaleDefinition),
}

/// What happens once the last boss of a kind is dead: what a line with this
/// special and tag does. See the [example](Boss::from_name).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BossAction {
    /// Whose death it is.
    pub boss: Boss,
    /// The number of the line special.
    pub special: u16,
    /// The tag of the sectors it acts on.
    pub tag: u16,
}

/// The kind of actor that is a boss. See the [example](Self::from_name).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Boss {
    /// The thing with this number, as in DeHackEd's `Thing` blocks.
    Thing(u32),
    /// What a map places by this editor number. Source:
    /// ID24's `bossactionednum`.
    EditorNumber(u16),
}

impl Boss {
    /// The thing with a name of the `UMAPINFO` specification, in any case. A
    /// thing that a patch adds is `Deh_Actor_` with a number that counts from
    /// 0, so one less than its `Thing` block has. ID24's own things, which the
    /// specification does not name, start with `ID24` or `DEHTHING_`.
    ///
    /// ```
    /// use redlink_definitions::Boss;
    ///
    /// assert_eq!(Boss::from_name("Cyberdemon"), Some(Boss::Thing(22)));
    /// assert_eq!(Boss::from_name("deh_actor_150"), Some(Boss::Thing(151)));
    /// let tyrant = Some(Boss::Thing(0x9000_0005));
    /// assert_eq!(Boss::from_name("ID24Tyrant"), tyrant);
    /// assert_eq!(Boss::from_name("DEHTHING_Tyrant"), tyrant);
    /// assert_eq!(Boss::from_name("Nobody"), None);
    /// ```
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        let name = name.to_ascii_lowercase();
        let number = if let Some(index) = name.strip_prefix("deh_actor_") {
            index.parse().ok().and_then(|it: u32| it.checked_add(1))
        } else if let Some(name) = name.strip_prefix("dehthing_") {
            thing_number_by_name(&format!("id24{name}"))
        } else {
            match name.as_str() {
                "bosseye" => Some(27),
                "gibbedmarine" => Some(119),
                "musicchanger" => Some(145),
                _ => thing_number_by_name(&name),
            }
        };
        number.map(Self::Thing)
    }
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

/// What WADs make of the episodes in the New Game menu.
///
/// ```
/// use redlink_definitions::{EpisodeList, LumpName, MapEntry, MapEpisode};
///
/// let episode = |name: &str| MapEpisode {
///     picture: LumpName::default(),
///     name: name.to_owned(),
///     key: None,
/// };
/// let mut list = EpisodeList::default();
/// let episodes = vec![episode("One")];
/// list.add(
///     LumpName::parse("MAP01")?,
///     &MapEntry { episodes, ..MapEntry::default() },
/// );
/// assert!(!list.drops_original && list.added.len() == 1);
///
/// // A map that clears the list also drops what other maps added.
/// let episodes = vec![episode("Two"), episode("Three")];
/// list.add(
///     LumpName::parse("MAP11")?,
///     &MapEntry { clears_episodes: true, episodes, ..MapEntry::default() },
/// );
/// assert!(list.drops_original && list.added.len() == 2);
/// # Ok::<(), redlink_definitions::LumpNameError>(())
/// ```
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EpisodeList {
    /// Whether the original's episodes are gone.
    pub drops_original: bool,
    /// The WADs' own, each with the map it starts on.
    pub added: Vec<(LumpName, MapEpisode)>,
}

impl EpisodeList {
    /// The most rows the menu has. Source: the `UMAPINFO` specification.
    pub const MOST: usize = 10;

    /// Follows what the entry of `map` says about episodes. See the
    /// [example](Self).
    pub fn add(&mut self, map: LumpName, entry: &MapEntry) {
        if entry.clears_episodes {
            self.drops_original = true;
            self.added.clear();
        }
        let own = entry.episodes.iter().map(|episode| (map, episode.clone()));
        self.added.extend(own);
    }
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
