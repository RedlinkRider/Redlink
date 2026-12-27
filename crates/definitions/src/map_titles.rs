//! The map titles, from the language data or a patch.

use crate::GameDefinitions;
use crate::language::GameMission;

/// The title in `game` for a source name such as `HUSTR_E1M1`, with its level
/// prefix, as the automap shows it, if `mission`'s game has it.
/// See the [example](crate::GameMessage).
#[must_use]
pub fn classic_map_title<'a>(
    game: &'a GameDefinitions,
    mission: GameMission,
    key: &str,
) -> Option<&'a str> {
    game.string(mission, &key.to_ascii_uppercase())
}
