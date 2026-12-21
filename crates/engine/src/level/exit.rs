//! Where an exit leads: the next map, and whether a finale comes first.
//! Source: `G_DoCompleted`, `G_WorldDone`.

use redlink_definitions::LumpName;
use redlink_definitions::{MapNamingScheme, parse_episode_map};

use crate::ExitKind;

/// What follows a level once its exit is taken.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MapExitRoute {
    /// The next map; `None` at the end of the game or when it is missing.
    pub destination: Option<LumpName>,
    /// Whether the game shows a finale before loading the destination map.
    pub finale_before_destination: bool,
    /// Whether the route was taken through the map's secret exit.
    pub secret_exit: bool,
}

impl MapExitRoute {
    /// The route for leaving `current` through `exit`. `map_exists` tells
    /// whether the loaded archives hold a map.
    ///
    /// ```
    /// use redlink_definitions::MapNamingScheme;
    /// use redlink_engine::{ExitKind, MapExitRoute};
    ///
    /// let (map, next) = ("MAP15".parse()?, "MAP31".parse()?);
    /// let route = MapExitRoute::new(
    ///     MapNamingScheme::Numbered,
    ///     map,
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
        exit: ExitKind,
        map_exists: impl FnOnce(LumpName) -> bool,
    ) -> Self {
        let name = current.as_str();
        let (next, finale_before_destination) = match naming_scheme {
            MapNamingScheme::Episodes => (
                next_episode_map(name, exit),
                exit == ExitKind::Normal && name.ends_with("M8"),
            ),
            MapNamingScheme::Numbered => {
                (next_numbered_map(name, exit), numbered_finale(name, exit))
            }
        };
        Self {
            destination: next
                .and_then(|next| LumpName::parse(&next).ok())
                .filter(|&next| map_exists(next)),
            finale_before_destination,
            secret_exit: exit == ExitKind::Secret,
        }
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
