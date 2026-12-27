//! What every number means: line and sector specials under each
//! compatibility profile and map format, pickups and things.

use std::fmt::Write as _;

use redlink_definitions::GameDefinitions;
use redlink_engine::{
    CompatLevel, CompatibilityProfile, GameFamily, decode_line_special,
    decode_sector_special, doom_pickup_kind,
};
use redlink_resources::MapFormat;

use super::digest::Digest;

/// Boom's generalized line specials, one of each kind and its edges.
const GENERALIZED_LINES: [i32; 9] =
    [0x2000, 0x3000, 0x3c00, 0x2f80, 0x2c63, 0x6000, 0x7ff7, 0x8000, 0xC000];

pub(super) fn numbers() -> String {
    let boom = CompatibilityProfile::new(GameFamily::Doom, CompatLevel::Boom);
    let profiles = [
        CompatibilityProfile::DEFAULT,
        CompatibilityProfile::new(GameFamily::Doom, CompatLevel::Doom12),
        CompatibilityProfile::new(GameFamily::Doom, CompatLevel::Doom1666),
        boom,
        CompatibilityProfile::new(GameFamily::Doom, CompatLevel::Mbf21),
        CompatibilityProfile::new(GameFamily::Heretic, CompatLevel::Doom19),
        CompatibilityProfile::new(GameFamily::Strife, CompatLevel::Doom19),
    ];
    let mut text = String::new();
    for profile in profiles {
        for format in [MapFormat::Doom, MapFormat::Hexen, MapFormat::Udmf] {
            let mut lines = Digest::new();
            let mut sectors = Digest::new();
            for raw in -5..=70_000 {
                lines.debug(&decode_line_special(raw, format, profile));
            }
            for raw in -5..=70_000 {
                sectors.debug(&decode_sector_special(raw, format, profile));
            }
            let _ = writeln!(
                text,
                "{profile:?} {format:?} lines {:016x} sectors {:016x}",
                lines.value(),
                sectors.value()
            );
        }
    }
    let classic = CompatibilityProfile::DEFAULT;
    for raw in 0..=141 {
        let _ = writeln!(
            text,
            "{raw} {:?} | {:?}",
            decode_line_special(raw, MapFormat::Doom, classic),
            decode_sector_special(raw, MapFormat::Doom, classic)
        );
    }
    for raw in GENERALIZED_LINES {
        let action = decode_line_special(raw, MapFormat::Doom, boom);
        let _ = writeln!(text, "{raw:#x} {action:?}");
    }
    let game = GameDefinitions::builtin();
    for type_id in 0..=4000 {
        if let Some(kind) = doom_pickup_kind(game, type_id) {
            let _ = writeln!(text, "pickup {type_id} {kind:?}");
        }
    }
    for type_id in 0..=4000 {
        let Some(thing) = game.map_thing(type_id) else { continue };
        let flags = thing.flags;
        let sprite = game.state(thing.states.spawn).and_then(|state| {
            game.sprite(state.sprite).zip(state.frame_letter())
        });
        let _ = writeln!(
            text,
            "thing {type_id} {sprite:?} size {}x{} health {} item {} solid {} \
             hangs {}",
            thing.radius,
            thing.height,
            thing.health,
            flags.special,
            flags.solid,
            flags.spawn_ceiling
        );
    }
    text
}
