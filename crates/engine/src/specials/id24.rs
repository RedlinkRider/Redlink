//! ID24's numbered line specials, from 2048 on.
//!
//! The numbers and what they do are facts from the ID24 specification, version
//! 0.99.2 (`Mapping_Additions.md`).

use super::{FlatPlacement, LineAction, LineSpecial, PlacedFlats};

/// Translates a numbered line special that ID24 added. `None` for any other
/// number.
pub(super) fn numbered_line_special(raw: i32) -> Option<LineSpecial> {
    let action = match raw {
        2048..=2056 => {
            let flats = match (raw - 2048) % 3 {
                0 => PlacedFlats::Floor,
                1 => PlacedFlats::Ceiling,
                _ => PlacedFlats::Both,
            };
            let placement = match raw {
                2048..=2050 => FlatPlacement::Shift,
                2051..=2053 => FlatPlacement::Turn,
                _ => FlatPlacement::ShiftAndTurn,
            };
            LineAction::PlaceFlats(flats, placement)
        }
        _ => return None,
    };
    Some(LineSpecial { raw, trigger: None, action })
}
