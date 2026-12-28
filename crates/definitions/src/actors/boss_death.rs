//! What killing the last boss of a class does on the classic maps that
//! expect it. Source: `A_BossDeath`.

use super::Mbf21Flag;

/// The sector tag most boss deaths act on.
const TAG: u16 = 666;
/// The sector tag the arachnotrons' death on MAP07 acts on.
const MAP07_ARACHNOTRON_TAG: u16 = 667;

/// The effect of a boss death on the sectors tagged `tag`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BossDeathEffect {
    /// Lowers floors to the lowest neighboring floor.
    LowerFloorToLowest {
        /// Sector tag whose floors lower to the lowest neighboring floor.
        tag: u16,
    },
    /// Raises floors by the height of their shortest lower texture.
    RaiseFloorByLowerTexture {
        /// Sector tag whose floors rise by the height of their shortest lower texture.
        tag: u16,
    },
    /// Opens doors to stay open.
    OpenDoor {
        /// Sector tag whose doors open and remain open.
        tag: u16,
    },
    /// Opens doors at blazing speed to stay open.
    BlazeOpenDoor {
        /// Sector tag whose doors open at blazing speed and remain open.
        tag: u16,
    },
    /// Exit the current level when this boss-death effect triggers.
    ExitLevel,
}

impl BossDeathEffect {
    /// The sector tag the effect acts on.
    /// See the [example](boss_death_specials).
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

/// A boss death special: `effect` happens once no more bosses with `flag` of the
/// same class live.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BossDeathSpecial {
    /// The flag of the monsters the last of which triggers the effect.
    pub flag: Mbf21Flag,
    /// What happens then.
    pub effect: BossDeathEffect,
}

const fn special(flag: Mbf21Flag, effect: BossDeathEffect) -> BossDeathSpecial {
    BossDeathSpecial { flag, effect }
}

/// The boss death specials of the map named `map`, as in Doom 1.9 and
/// Doom II.
///
/// ```
/// use redlink_definitions::actors::{Mbf21Flag, boss_death_specials};
///
/// let special = boss_death_specials("E1M8").first().ok_or("no special")?;
/// assert_eq!(special.flag, Mbf21Flag::E1M8Boss);
/// assert_eq!(special.effect.tag(), Some(666));
/// assert!(boss_death_specials("E1M1").is_empty());
/// # Ok::<(), &'static str>(())
/// ```
#[must_use]
pub fn boss_death_specials(map: &str) -> &'static [BossDeathSpecial] {
    use BossDeathEffect::{
        BlazeOpenDoor, ExitLevel, LowerFloorToLowest, RaiseFloorByLowerTexture,
    };
    use Mbf21Flag::{
        E1M8Boss, E2M8Boss, E3M8Boss, E4M6Boss, E4M8Boss, Map07Boss1,
        Map07Boss2,
    };
    const LOWER: BossDeathEffect = LowerFloorToLowest { tag: TAG };
    const E1M8: [BossDeathSpecial; 1] = [special(E1M8Boss, LOWER)];
    const E2M8: [BossDeathSpecial; 1] = [special(E2M8Boss, ExitLevel)];
    const E3M8: [BossDeathSpecial; 1] = [special(E3M8Boss, ExitLevel)];
    const E4M6: [BossDeathSpecial; 1] =
        [special(E4M6Boss, BlazeOpenDoor { tag: TAG })];
    const E4M8: [BossDeathSpecial; 1] = [special(E4M8Boss, LOWER)];
    const MAP07: [BossDeathSpecial; 2] = [
        special(Map07Boss1, LOWER),
        special(
            Map07Boss2,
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
