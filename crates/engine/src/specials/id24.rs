//! ID24's numbered line specials, from 2048 on.
//!
//! The numbers and what they do are facts from the ID24 specification, version
//! 0.99.2 (`Mapping_Additions.md`).

use super::doom::{self, Class};
use super::{
    ExitKind, FlatPlacement, LineAction, LineSpecial, PlacedFlats,
    ScrollAction, ScrollDrive, SongChange, Trigger,
};

/// Translates a numbered line special that ID24 added. `None` for any other
/// number.
pub(super) fn numbered_line_special(raw: i32) -> Option<LineSpecial> {
    let (trigger, action) = match raw {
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
            (None, LineAction::PlaceFlats(flats, placement))
        }
        2057..=2068 => {
            let looping = raw < 2063;
            let song = SongChange { looping, resets: false };
            (Some(each_way(raw - 2057)), LineAction::ChangeMusic(song))
        }
        2069..=2074 => {
            let (exit, class) = match raw {
                2069..=2071 => (ExitKind::Normal, raw - 2069),
                _ => (ExitKind::Secret, raw - 2072),
            };
            (Some(once(class)), LineAction::ResetExit(exit))
        }
        2075 => (None, LineAction::SetColormap),
        2076..=2081 => (Some(each_way(raw - 2076)), LineAction::SetColormap),
        2082 | 2083 => {
            let texels_per_tic = if raw == 2082 { 1 } else { -1 };
            let both_sides = true;
            (
                None,
                LineAction::Scroll(ScrollAction::Wall {
                    texels_per_tic,
                    both_sides,
                }),
            )
        }
        2084..=2086 => {
            let drive = match raw {
                2084 => ScrollDrive::Constant,
                2085 => ScrollDrive::Displacement,
                _ => ScrollDrive::Accelerative,
            };
            let both_sides = true;
            let walls =
                ScrollAction::TaggedWallsByOffsets { drive, both_sides };
            (None, LineAction::Scroll(walls))
        }
        2087..=2098 => {
            let looping = raw < 2093;
            let song = SongChange { looping, resets: true };
            (Some(each_way(raw - 2087)), LineAction::ChangeMusic(song))
        }
        _ => return None,
    };
    Some(LineSpecial { raw, trigger, action })
}

/// The trigger of the lines of one action, which count through crossing, using
/// and shooting, each once and then again and again.
const fn each_way(line: i32) -> Trigger {
    let class = match line % 6 {
        0 => Class::W1,
        1 => Class::WR,
        2 => Class::S1,
        3 => Class::SR,
        4 => Class::G1,
        _ => Class::GR,
    };
    doom::trigger(class, false)
}

/// The trigger of the first, second and third line of three that work once.
const fn once(line: i32) -> Trigger {
    let class = match line {
        0 => Class::W1,
        1 => Class::S1,
        _ => Class::G1,
    };
    doom::trigger(class, false)
}
