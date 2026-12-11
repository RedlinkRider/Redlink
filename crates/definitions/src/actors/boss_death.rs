//! What killing the last boss of a class does on the classic maps that
//! expect it. Source: `A_BossDeath`.

use super::ActorClass;

/// The sector tag most boss deaths act on.
const TAG: u16 = 666;
/// The sector tag the arachnotrons' death on MAP07 acts on.
const MAP07_ARACHNOTRON_TAG: u16 = 667;

/// The effect of a boss death on the sectors tagged `tag`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BossDeathEffect {
    /// Lowers floors to the lowest neighboring floor.
    LowerFloorToLowest {
        tag: u16,
    },
    /// Raises floors by the height of their shortest lower texture.
    RaiseFloorByLowerTexture {
        tag: u16,
    },
    /// Opens doors to stay open.
    OpenDoor {
        tag: u16,
    },
    /// Opens doors at blazing speed to stay open.
    BlazeOpenDoor {
        tag: u16,
    },
    ExitLevel,
}

impl BossDeathEffect {
    /// The sector tag the effect acts on.
    #[must_use]
    pub const fn tag(self) -> Option<u16> {
        match self {
            Self::LowerFloorToLowest { tag }
            | Self::RaiseFloorByLowerTexture { tag }
            | Self::OpenDoor { tag }
            | Self::BlazeOpenDoor { tag } => Some(tag),
            Self::ExitLevel => None,
        }
    }
}

/// What the death of the last Commander Keen does on any map. Source:
/// `A_KeenDie`.
pub const KEEN_DEATH_EFFECT: BossDeathEffect =
    BossDeathEffect::OpenDoor { tag: TAG };

/// A boss death special: `effect` happens once no `class` actor lives.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BossDeathSpecial {
    pub class: ActorClass,
    pub effect: BossDeathEffect,
}

const fn special(
    class: ActorClass,
    effect: BossDeathEffect,
) -> BossDeathSpecial {
    BossDeathSpecial { class, effect }
}

/// The boss death specials of the map named `map`, as in Doom 1.9 and
/// Doom II.
#[must_use]
pub fn boss_death_specials(map: &str) -> &'static [BossDeathSpecial] {
    use ActorClass::{
        Arachnotron, BaronOfHell, Cyberdemon, Fatso, SpiderMastermind,
    };
    use BossDeathEffect::{
        BlazeOpenDoor, ExitLevel, LowerFloorToLowest, RaiseFloorByLowerTexture,
    };
    const LOWER: BossDeathEffect = LowerFloorToLowest { tag: TAG };
    const E1M8: [BossDeathSpecial; 1] = [special(BaronOfHell, LOWER)];
    const E2M8: [BossDeathSpecial; 1] = [special(Cyberdemon, ExitLevel)];
    const E3M8: [BossDeathSpecial; 1] = [special(SpiderMastermind, ExitLevel)];
    const E4M6: [BossDeathSpecial; 1] =
        [special(Cyberdemon, BlazeOpenDoor { tag: TAG })];
    const E4M8: [BossDeathSpecial; 1] = [special(SpiderMastermind, LOWER)];
    const MAP07: [BossDeathSpecial; 2] = [
        special(Fatso, LOWER),
        special(
            Arachnotron,
            RaiseFloorByLowerTexture { tag: MAP07_ARACHNOTRON_TAG },
        ),
    ];
    match map.to_ascii_uppercase().as_str() {
        "E1M8" => &E1M8,
        "E2M8" => &E2M8,
        "E3M8" => &E3M8,
        "E4M6" => &E4M6,
        "E4M8" => &E4M8,
        "MAP07" => &MAP07,
        _ => &[],
    }
}
