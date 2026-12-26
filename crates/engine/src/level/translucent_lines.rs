//! Lines whose middle texture is translucent.
//!
//! Source: Boom's line 260, which `P_SetupLevel` resolves into `tranlump`;
//! only the facts are used.

use std::collections::BTreeSet;

use super::RuntimeLevel;
use crate::specials::LineAction;

/// The lines that line 260 makes translucent, by index: those with its tag,
/// or without a tag, itself.
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_engine::translucent_lines;
///
/// assert!(translucent_lines(&room::level()?).is_empty());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn translucent_lines(level: &RuntimeLevel) -> BTreeSet<usize> {
    let mut lines = BTreeSet::new();
    let mut tags = BTreeSet::new();
    for (index, line) in level.lines().enumerate() {
        if line.special.action != LineAction::Translucent {
            continue;
        }
        if line.tag == 0 {
            lines.insert(index);
        } else {
            tags.insert(line.tag);
        }
    }
    if !tags.is_empty() {
        let tagged = level.lines().enumerate();
        let tagged = tagged.filter(|(_, line)| tags.contains(&line.tag));
        lines.extend(tagged.map(|(index, _)| index));
    }
    lines
}

#[cfg(test)]
mod tests;
