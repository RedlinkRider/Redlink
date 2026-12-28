//! Rules that a WAD sets for itself in its `OPTIONS` lump.

use super::CompatibilityStandard::{self, Boom, Mbf};

/// An entry of the `OPTIONS` lump. One whose name starts with `comp_` brings
/// back a behavior of the original when it is on.
///
/// Only the entries whose behavior Redlink has are here. Source: MBF's
/// options and the MBF21 specification of the lump.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum CompatOption {
    /// `comp_blazing`: blazing doors sound twice as they shut.
    Blazing,
    /// `comp_doorlight`: doors light no tagged sectors.
    DoorLight,
    /// `comp_doorstuck`: monsters get stuck in door tracks.
    DoorStuck,
    /// `comp_dropoff`: monsters pushed over a ledge stay there.
    Dropoff,
    /// `comp_falloff`: objects stay on ledges they hang over.
    Falloff,
    /// `comp_floors`: floors and ceilings pass through what is in their way.
    Floors,
    /// `comp_god`: god mode has limits.
    God,
    /// `comp_friendlyspawn`: what a thing spawns fights on its side.
    FriendlySpawn,
    /// `comp_ledgeblock`: nothing but a conveyor moves monsters over a ledge.
    LedgeBlock,
    /// `comp_model`: a sector may be its own neighbor, and similar quirks.
    Model,
    /// `comp_pain`: pain elementals stop at 20 lost souls.
    Pain,
    /// `comp_pursuit`: monsters stay after a target they have lost sight of.
    Pursuit,
    /// `comp_reservedlineflag`: line flag 2048 takes away those of later
    /// standards.
    ReservedLineFlag,
    /// `comp_respawn`: monsters that were not on the map from the start do not
    /// respawn.
    Respawn,
    /// `comp_skull`: pain elementals spit lost souls past walls.
    Skull,
    /// `comp_soul`: charging lost souls do not bounce off ceilings.
    Soul,
    /// `comp_stairs`: stairs count busy sectors as steps.
    Stairs,
    /// `comp_staylift`: monsters walk off a lift their target stands on.
    StayLift,
    /// `comp_telefrag`: monsters telefrag on MAP30 alone, but all of them.
    Telefrag,
    /// `comp_vile`: arch-viles raise crushed corpses as ghosts.
    Vile,
    /// `comp_voodooscroller`: slow conveyors carry voodoo dolls too slowly.
    VoodooScroller,
    /// `comp_zerotags`: lines without a tag act on sectors without one.
    ZeroTags,
    /// `comp_zombie`: dead players can leave the level.
    Zombie,
    /// `dog_jumping`: dogs jump down to a friend.
    DogJumping,
    /// `help_friends`: monsters turn on those that hurt a friend badly.
    HelpFriends,
    /// `monkeys`: monsters climb steep stairs.
    Monkeys,
    /// `monster_avoid_hazards`: monsters keep away from moving ceilings.
    MonsterAvoidHazards,
    /// `monster_backing`: monsters that shoot back away from those that only
    /// bite.
    MonsterBacking,
    /// `monster_friction`: ice and mud work on monsters.
    MonsterFriction,
    /// `monster_infighting`: monsters turn on others that hurt them.
    MonsterInfighting,
    /// `monsters_remember`: monsters go back to an earlier enemy.
    MonstersRemember,
}

/// What Redlink knows of an option.
struct Known {
    /// Its name in the lump.
    name: &'static str,
    option: CompatOption,
    /// The oldest standard under which a WAD can set it: MBF for its own
    /// monster behavior, and Boom for the rest.
    since: CompatibilityStandard,
    /// Whether it is on when the WAD does not say: in Doom, Boom, MBF and
    /// from MBF21 on.
    defaults: [bool; 4],
}

const fn known(
    name: &'static str,
    option: CompatOption,
    since: CompatibilityStandard,
    defaults: [u8; 4],
) -> Known {
    let [doom, boom, mbf, mbf21] = defaults;
    let defaults = [doom != 0, boom != 0, mbf != 0, mbf21 != 0];
    Known { name, option, since, defaults }
}

/// Every option, in the order of [`CompatOption`].
#[rustfmt::skip]
const OPTIONS: &[Known] = &[
    known("comp_blazing", CompatOption::Blazing, Boom, [1, 0, 0, 0]),
    known("comp_doorlight", CompatOption::DoorLight, Boom, [1, 0, 0, 0]),
    known("comp_doorstuck", CompatOption::DoorStuck, Boom, [1, 0, 0, 0]),
    known("comp_dropoff", CompatOption::Dropoff, Mbf, [1, 1, 0, 0]),
    known("comp_falloff", CompatOption::Falloff, Mbf, [1, 1, 0, 0]),
    known("comp_floors", CompatOption::Floors, Boom, [1, 0, 0, 0]),
    known("comp_god", CompatOption::God, Boom, [1, 0, 0, 0]),
    known("comp_friendlyspawn", CompatOption::FriendlySpawn, Mbf, [1, 1, 1, 1]),
    known("comp_ledgeblock", CompatOption::LedgeBlock, Boom, [1, 0, 0, 1]),
    known("comp_model", CompatOption::Model, Boom, [1, 0, 0, 0]),
    known("comp_pain", CompatOption::Pain, Boom, [1, 0, 0, 0]),
    known("comp_pursuit", CompatOption::Pursuit, Mbf, [1, 1, 0, 1]),
    known("comp_reservedlineflag", CompatOption::ReservedLineFlag, Boom, [1, 1, 1, 1]),
    known("comp_respawn", CompatOption::Respawn, Boom, [1, 1, 1, 0]),
    known("comp_skull", CompatOption::Skull, Boom, [1, 0, 0, 0]),
    known("comp_soul", CompatOption::Soul, Boom, [1, 1, 1, 0]),
    known("comp_stairs", CompatOption::Stairs, Boom, [1, 0, 0, 0]),
    known("comp_staylift", CompatOption::StayLift, Mbf, [1, 1, 0, 0]),
    known("comp_telefrag", CompatOption::Telefrag, Boom, [1, 1, 0, 0]),
    known("comp_vile", CompatOption::Vile, Boom, [1, 0, 0, 0]),
    known("comp_voodooscroller", CompatOption::VoodooScroller, Boom, [1, 1, 1, 0]),
    known("comp_zerotags", CompatOption::ZeroTags, Boom, [1, 0, 0, 0]),
    known("comp_zombie", CompatOption::Zombie, Boom, [1, 1, 0, 1]),
    known("dog_jumping", CompatOption::DogJumping, Mbf, [0, 0, 1, 1]),
    known("help_friends", CompatOption::HelpFriends, Mbf, [0, 0, 0, 0]),
    known("monkeys", CompatOption::Monkeys, Mbf, [0, 0, 0, 0]),
    known("monster_avoid_hazards", CompatOption::MonsterAvoidHazards, Mbf, [0, 0, 1, 1]),
    known("monster_backing", CompatOption::MonsterBacking, Mbf, [0, 0, 0, 0]),
    known("monster_friction", CompatOption::MonsterFriction, Mbf, [1, 1, 1, 1]),
    known("monster_infighting", CompatOption::MonsterInfighting, Mbf, [1, 1, 1, 1]),
    known("monsters_remember", CompatOption::MonstersRemember, Boom, [0, 1, 1, 1]),
];

impl CompatOption {
    /// The option called `name` in the lump, in any case.
    /// See the [example](CompatOptions).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        OPTIONS
            .iter()
            .find(|known| known.name.eq_ignore_ascii_case(name))
            .map(|known| known.option)
    }

    fn known(self) -> Option<&'static Known> {
        OPTIONS.get(self as usize)
    }

    /// Whether the option is on under `standard` when the WAD does not say.
    pub(super) fn default_under(self, standard: CompatibilityStandard) -> bool {
        let column = match standard {
            CompatibilityStandard::Vanilla => 0,
            Boom => 1,
            Mbf => 2,
            CompatibilityStandard::Mbf21 | CompatibilityStandard::Id24 => 3,
        };
        self.known()
            .and_then(|known| known.defaults.get(column).copied())
            .unwrap_or_default()
    }

    /// Whether a WAD can set the option under `standard`.
    pub(super) fn can_be_set_under(
        self,
        standard: CompatibilityStandard,
    ) -> bool {
        self.known().is_some_and(|known| standard.includes(known.since))
    }

    const fn bit(self) -> u32 {
        1 << self as u32
    }
}

/// What a WAD's `OPTIONS` lump says about each [`CompatOption`], and whether
/// the WAD leaves its level open.
///
/// ```
/// use redlink_definitions::{
///     CompatLevel, CompatOption, CompatOptions, CompatibilityProfile, GameFamily,
/// };
///
/// let vile = CompatOption::from_name("comp_vile").unwrap();
/// let options = CompatOptions::default().with(vile, true);
/// assert_eq!(options.get(vile), Some(true));
/// assert_eq!(options.get(CompatOption::Pain), None);
///
/// let mbf21 = CompatibilityProfile::new(GameFamily::Doom, CompatLevel::Mbf21);
/// assert!(!mbf21.crushed_corpses_rise_as_ghosts());
/// assert!(mbf21.with_options(options).crushed_corpses_rise_as_ghosts());
///
/// let options = options.with_friend_distance(64);
/// assert_eq!(mbf21.with_options(options).friend_distance(), 64);
///
/// // Without a level of its own, a WAD keeps what MBF21 added to maps.
/// let boom = CompatibilityProfile::new(GameFamily::Doom, CompatLevel::Boom);
/// assert!(!boom.has_mbf21_specials());
/// let open = CompatOptions::default().with_open_level();
/// assert!(boom.with_options(open).has_mbf21_specials());
/// ```
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CompatOptions {
    /// The bits of the options that the WAD sets.
    set: u32,
    /// The bits of those it turns on.
    on: u32,
    /// The one entry with a number, `friend_distance`.
    pub(super) friend_distance: Option<u16>,
    /// Whether the WAD names no level, so that nothing in it is too new.
    pub(super) open_level: bool,
}

impl CompatOptions {
    /// Nothing set: every option is as the level has it.
    pub(super) const NONE: Self =
        Self { set: 0, on: 0, friend_distance: None, open_level: false };

    /// These options with `option` turned on or off.
    /// See the [example](Self).
    #[must_use]
    pub const fn with(self, option: CompatOption, on: bool) -> Self {
        let bit = option.bit();
        Self {
            set: self.set | bit,
            on: if on { self.on | bit } else { self.on & !bit },
            ..self
        }
    }

    /// These options with `friend_distance`, how near friends come to whom
    /// they follow, in map units. See the [example](Self).
    #[must_use]
    pub const fn with_friend_distance(self, distance: u16) -> Self {
        Self { friend_distance: Some(distance), ..self }
    }

    /// These options for a WAD that names no level: its maps keep what later
    /// standards added, as its patches do. See the [example](Self).
    #[must_use]
    pub const fn with_open_level(self) -> Self {
        Self { open_level: true, ..self }
    }

    /// Whether the WAD turns `option` on or off, or [`None`] when it does not
    /// say. See the [example](Self).
    #[must_use]
    pub const fn get(self, option: CompatOption) -> Option<bool> {
        if self.set & option.bit() == 0 {
            None
        } else {
            Some(self.on & option.bit() != 0)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CompatOption, OPTIONS};

    #[test]
    fn every_option_is_found_by_its_place_and_its_name() {
        for (place, known) in OPTIONS.iter().enumerate() {
            assert_eq!(known.option as usize, place, "{}", known.name);
            let found = CompatOption::from_name(known.name);
            assert_eq!(found, Some(known.option));
        }
    }
}
