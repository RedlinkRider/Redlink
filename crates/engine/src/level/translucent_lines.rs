//! Lines whose middle texture is translucent.
//!
//! Source: Boom's line 260, which `P_SetupLevel` resolves into `tranlump`;
//! only the facts are used.

use std::collections::BTreeMap;

use super::RuntimeLevel;
use crate::specials::LineAction;

/// The lines that line 260 makes translucent, by index: those with its tag,
/// or without a tag, itself. Each comes with the front sidedef of the line
/// 260 that does it, whose middle texture may name a table of mixed colors;
/// of several, the last one counts.
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_engine::translucent_lines;
///
/// assert!(translucent_lines(&room::level()?).is_empty());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn translucent_lines(
    level: &RuntimeLevel,
) -> BTreeMap<usize, Option<usize>> {
    let mut lines = BTreeMap::new();
    let mut tags = BTreeMap::new();
    for (index, line) in level.lines().enumerate() {
        if line.special.action != LineAction::Translucent {
            continue;
        }
        if line.tag == 0 {
            lines.insert(index, line.front_sidedef);
        } else {
            tags.insert(line.tag, line.front_sidedef);
        }
    }
    if !tags.is_empty() {
        let tagged = level.lines().enumerate();
        lines.extend(
            tagged.filter_map(|(index, line)| {
                Some((index, *tags.get(&line.tag)?))
            }),
        );
    }
    lines
}

#[cfg(test)]
mod tests;
