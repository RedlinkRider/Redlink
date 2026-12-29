//! Where an exit leads: the next map, and whether a finale comes first.
//! Source: `G_DoCompleted`, `G_WorldDone`.

use redlink_definitions::{
    LumpName, MapEntry, MapNamingScheme, Setting, parse_episode_map,
};

use crate::ExitKind;

/// What follows a level once its exit is taken.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MapExitRoute {
    /// The next map; `None` at the end of the game or when it is missing.
    pub destination: Option<LumpName>,
    /// Whether the game shows a finale, a story or an ending, before loading
    /// the destination map.
    pub finale_before_destination: bool,
    /// Whether the route was taken through the map's secret exit.
    pub secret_exit: bool,
}

impl MapExitRoute {
    /// The route for leaving `current` through `exit`. `entry` is what a WAD
    /// says about the map, and `map_exists` tells whether the loaded archives
    /// hold a map.
    ///
    /// ```
    /// use redlink_definitions::MapNamingScheme;
    /// use redlink_engine::{ExitKind, MapExitRoute};
    ///
    /// let (map, next) = ("MAP15".parse()?, "MAP31".parse()?);
    /// let route = MapExitRoute::new(
    ///     MapNamingScheme::Numbered,
    ///     map,
    ///     None,
    ///     ExitKind::Secret,
    ///     |map| map == next,
    /// );
    /// assert_eq!(route.destination, Some(next));
    /// assert!(route.secret_exit);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn new(
        naming_scheme: MapNamingScheme,
        current: LumpName,
        entry: Option<&MapEntry>,
        exit: ExitKind,
        map_exists: impl FnOnce(LumpName) -> bool,
    ) -> Self {
        let name = current.as_str();
        let classic_next = |exit| {
            let next = match naming_scheme {
                MapNamingScheme::Episodes => next_episode_map(name, exit),
                MapNamingScheme::Numbered => next_numbered_map(name, exit),
            };
            next.and_then(|next| LumpName::parse(&next).ok())
        };
        let classic_finale = match naming_scheme {
            MapNamingScheme::Episodes => {
                exit == ExitKind::Normal && name.ends_with("M8")
            }
            MapNamingScheme::Numbered => numbered_finale(name, exit),
        };
        let next = match entry {
            Some(entry) => entry_next(entry, exit)
                .or_else(|| classic_next(ExitKind::Normal))
                .or_else(|| next_in_order(naming_scheme, name)),
            None => classic_next(exit),
        };
        let destination = next.filter(|&next| map_exists(next));
        let secret_exit = exit == ExitKind::Secret;
        let story = entry.and_then(|entry| entry.story_after(secret_exit));
        let finale_before_destination = match story {
            Some(Setting::Given(_)) => true,
            // Without its story, the last map still ends the game.
            Some(Setting::Cleared) => {
                classic_finale
                    && destination.is_none()
                    && ends_game(naming_scheme, name)
            }
            None => classic_finale,
        };
        Self { destination, finale_before_destination, secret_exit }
    }
}

/// The map an entry sends the player to. Without a `nextsecret` the secret
/// exit leads where the normal one does, even on maps whose secret exit the
/// original sends elsewhere, as the specification of `UMAPINFO` has it.
fn entry_next(entry: &MapEntry, exit: ExitKind) -> Option<LumpName> {
    let secret = entry.next_secret.filter(|_| exit == ExitKind::Secret);
    secret.or(entry.next)
}

/// The map after one whose number the original does not have, such as
/// `E5M1`, `MAP00` or `MAP100`; `None` after the last map of a game.
fn next_in_order(
    naming_scheme: MapNamingScheme,
    current: &str,
) -> Option<LumpName> {
    let (start, number) = current.split_at(current.rfind('M')? + 1);
    let digits = number.trim_start_matches(|it: char| !it.is_ascii_digit());
    let start = format!("{start}{}", number.strip_suffix(digits)?);
    let next = digits.parse::<u32>().ok()?.checked_add(1)?;
    let next = format!("{start}{next:0width$}", width = digits.len());
    let next = LumpName::parse(&next).ok();
    next.filter(|_| !ends_game(naming_scheme, current))
}

/// Whether the original ends the game or the episode after this map.
fn ends_game(naming_scheme: MapNamingScheme, map: &str) -> bool {
    match naming_scheme {
        MapNamingScheme::Episodes => map.ends_with("M8"),
        MapNamingScheme::Numbered => map == "MAP30",
    }
}

fn next_episode_map(current: &str, exit: ExitKind) -> Option<String> {
    let (episode, map) = parse_episode_map(current)?;
    let next = match (exit, map) {
        (ExitKind::Secret, _) => 9,
        (ExitKind::Normal, 8) => return None,
        // The secret map returns to the map after the one that led to it.
        (ExitKind::Normal, 9) => match episode {
            1 => 4,
            2 => 6,
            3 => 7,
            4 => 3,
            _ => return None,
        },
        (ExitKind::Normal, map) => map + 1,
    };
    Some(format!("E{episode}M{next}"))
}

fn next_numbered_map(current: &str, exit: ExitKind) -> Option<String> {
    let map: u8 = current.strip_prefix("MAP")?.parse().ok()?;
    let next = match (exit, map) {
        (_, 0 | 100..) => return None,
        (ExitKind::Secret, 15) => 31,
        (ExitKind::Secret, 31) => 32,
        (ExitKind::Normal, 31 | 32) => 16,
        (ExitKind::Normal, 30) => return None,
        (_, map) => map + 1,
    };
    Some(format!("MAP{next:02}"))
}

fn numbered_finale(current: &str, exit: ExitKind) -> bool {
    match exit {
        ExitKind::Normal => {
            matches!(current, "MAP06" | "MAP11" | "MAP20" | "MAP30")
        }
        ExitKind::Secret => matches!(current, "MAP15" | "MAP31"),
    }
}

#[cfg(test)]
mod tests;
