//! What killing the last boss of a class does on the classic maps that
//! expect it. Source: `A_BossDeath`.

use super::ActorClass;

/// The sector tag boss deaths act on.
pub const BOSS_DEATH_TAG: u16 = 666;

/// The effect of a boss death.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BossDeathEffect {
    /// Lowers floors tagged [`BOSS_DEATH_TAG`] to the lowest neighboring
    /// floor.
    LowerFloorToLowest,
    /// Opens doors tagged [`BOSS_DEATH_TAG`] at blazing speed to stay open.
    BlazeOpenDoor,
    ExitLevel,
}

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

/// The boss death specials of the map named `map`, as in Doom 1.9.
#[must_use]
pub fn boss_death_specials(map: &str) -> &'static [BossDeathSpecial] {
    use ActorClass::{BaronOfHell, Cyberdemon, SpiderMastermind};
    use BossDeathEffect::{BlazeOpenDoor, ExitLevel, LowerFloorToLowest};
    const E1M8: [BossDeathSpecial; 1] =
        [special(BaronOfHell, LowerFloorToLowest)];
    const E2M8: [BossDeathSpecial; 1] = [special(Cyberdemon, ExitLevel)];
    const E3M8: [BossDeathSpecial; 1] = [special(SpiderMastermind, ExitLevel)];
    const E4M6: [BossDeathSpecial; 1] = [special(Cyberdemon, BlazeOpenDoor)];
    const E4M8: [BossDeathSpecial; 1] =
        [special(SpiderMastermind, LowerFloorToLowest)];
    match map.to_ascii_uppercase().as_str() {
        "E1M8" => &E1M8,
        "E2M8" => &E2M8,
        "E3M8" => &E3M8,
        "E4M6" => &E4M6,
        "E4M8" => &E4M8,
        _ => &[],
    }
}
