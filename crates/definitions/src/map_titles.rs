//! The original map titles, from the language data.

use crate::language::GameMission;

/// The original title for a source name such as `HUSTR_E1M1`, with its level
/// prefix, as the automap shows it, if `mission`'s game has it.
/// See the [example](crate::GameMessage).
#[must_use]
pub fn classic_map_title(
    mission: GameMission,
    key: &str,
) -> Option<&'static str> {
    mission.string(&key.to_ascii_uppercase())
}
