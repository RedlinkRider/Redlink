//! Where an exit leads: the next map, and whether a finale comes first.
//! Source: `G_DoCompleted`, `G_WorldDone`.

use redlink_definitions::{
    Ending, FinaleDefinition, LumpName, MapEntry, MapNamingScheme, Setting,
    parse_episode_map,
};

use crate::{CAST_MAP, ExitKind};

/// What follows a level once its exit is taken.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MapExitRoute {
    /// The next map; `None` when it is missing or the game ends for good.
    pub destination: Option<LumpName>,
    /// Whether the game shows a finale, a story or an ending, before loading
    /// the destination map.
    pub finale_before_destination: bool,
    /// Whether the route was taken through the map's secret exit.
    pub secret_exit: bool,
    /// How the game ends, if it does. The original's endings are resolved:
    /// [`Ending::Classic`] only stands for the picture of an episode.
    pub ending: Option<Ending>,
    /// Whether the tallies show first.
    pub shows_tallies: bool,
    /// Whether the page that names the next map shows after the tallies.
    pub shows_next_map: bool,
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
                .or_else(|| {
                    let goes_on = !ends_game(naming_scheme, name)
                        || entry.ending == Some(Setting::Cleared);
                    next_in_order(name).filter(|_| goes_on)
                }),
            None => classic_next(exit),
        };
        let destination = next.filter(|&next| map_exists(next));
        let secret_exit = exit == ExitKind::Secret;
        let own_ending =
            entry.filter(|_| !secret_exit).and_then(|entry| entry.ending);
        let ending = match own_ending {
            // Only Heretic has the demon.
            Some(Setting::Given(ending)) if ending != Ending::Demon => {
                Some(ending)
            }
            Some(Setting::Cleared) => None,
            _ => classic_ending(naming_scheme, name, exit).filter(|_| {
                entry.is_none() || (destination.is_none() && !secret_exit)
            }),
        }
        .map(|ending| resolved(ending, naming_scheme, name));
        let goes_on = ending.is_none_or(
            |ending| matches!(ending, Ending::Own(own) if own.goes_on),
        );
        let destination = destination.filter(|_| goes_on);
        let story = entry.and_then(|entry| entry.story_after(secret_exit));
        let has_story = match story {
            Some(Setting::Given(_)) => true,
            Some(Setting::Cleared) => false,
            None => classic_finale,
        };
        // An episode's last map has no tallies. Source: `ga_victory` in
        // `G_DoCompleted`.
        let skips_tallies = entry
            .and_then(|entry| entry.no_intermission)
            .unwrap_or_else(|| {
                naming_scheme == MapNamingScheme::Episodes
                    && ends_game(naming_scheme, name)
            });
        Self {
            destination,
            finale_before_destination: has_story || ending.is_some(),
            secret_exit,
            ending,
            shows_tallies: ending.is_none() || !skips_tallies,
            shows_next_map: ending.is_none() || own_ending.is_none(),
        }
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
/// `E5M1`, `MAP00` or `MAP100`.
fn next_in_order(current: &str) -> Option<LumpName> {
    let (start, number) = current.split_at(current.rfind('M')? + 1);
    let digits = number.trim_start_matches(|it: char| !it.is_ascii_digit());
    let start = format!("{start}{}", number.strip_suffix(digits)?);
    let next = digits.parse::<u32>().ok()?.checked_add(1)?;
    let next = format!("{start}{next:0width$}", width = digits.len());
    LumpName::parse(&next).ok()
}

/// How the original ends the game after a map. An episode ends whichever
/// exit its last map is left by.
fn classic_ending(
    naming_scheme: MapNamingScheme,
    map: &str,
    exit: ExitKind,
) -> Option<Ending> {
    let ends = ends_game(naming_scheme, map)
        && (naming_scheme == MapNamingScheme::Episodes
            || exit == ExitKind::Normal);
    ends.then_some(Ending::Classic)
}

/// What the original's ending is for this map: Doom II's cast call, the
/// bunny of episode 3 or the picture of another episode. Source:
/// `F_StartFinale`, `F_Drawer`.
fn resolved(
    ending: Ending,
    naming_scheme: MapNamingScheme,
    map: &str,
) -> Ending {
    match (ending, naming_scheme) {
        (Ending::Classic, MapNamingScheme::Numbered) => Ending::CastCall,
        (Ending::Classic, _) if map.starts_with("E3M") => Ending::Bunny,
        _ => ending,
    }
}

/// Whether the original ends the game or the episode after this map.
fn ends_game(naming_scheme: MapNamingScheme, map: &str) -> bool {
    match naming_scheme {
        MapNamingScheme::Episodes => map.ends_with("M8"),
        MapNamingScheme::Numbered => map == CAST_MAP,
    }
}

impl MapExitRoute {
    /// The ending of a WAD's own that shows, if any.
    #[must_use]
    pub const fn own_ending(&self) -> Option<&'static FinaleDefinition> {
        match self.ending {
            Some(Ending::Own(own)) => Some(own),
            _ => None,
        }
    }

    /// Whether the original's story for `map` comes on this route. An
    /// episode's comes after its last map, or after any other where a WAD
    /// asks for the episode's own ending.
    pub(crate) fn has_classic_story(&self, map: &str) -> bool {
        parse_episode_map(map).is_none_or(|(_, number)| {
            let classic = [Ending::Classic, Ending::Bunny];
            number == 8 || self.ending.is_some_and(|it| classic.contains(&it))
        })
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
