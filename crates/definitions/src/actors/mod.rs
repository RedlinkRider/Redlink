//! The names of actor classes, weapons, state labels, flags and action
//! functions. What a class is like and does is in
//! [`GameDefinitions`](crate::GameDefinitions); action function behavior
//! lives in the engine. Terms follow `docs/glossary.md`.
//!
//! ```
//! use redlink_definitions::actors::{ActorClass, WeaponType};
//!
//! assert_eq!(WeaponType::Pistol.class(), ActorClass::Pistol);
//! assert_eq!(ActorClass::HellKnight.species(), ActorClass::BaronOfHell);
//! ```

use serde::{Deserialize, Serialize};

use crate::CompatibilityStandard;

mod actions;
mod boss_death;
mod id24_flags;
mod mbf21_flags;
mod states;
mod weapons;

pub use actions::{ActionFunction, SPAWN_FLY_MONSTERS};
pub use boss_death::{
    BossDeathEffect, BossDeathSpecial, KEEN_DEATH_EFFECT, boss_death_specials,
};
pub use id24_flags::{Id24Flag, Id24Flags};
pub use mbf21_flags::{Mbf21Flag, Mbf21Flags};
pub use states::StateLabel;
pub(crate) use weapons::ID24_FIRST;
pub use weapons::{AmmoType, WEAPONS, WeaponFlag, WeaponFlags, WeaponType};

/// Actor classes, named by their community class names.
///
/// ```
/// use redlink_definitions::actors::ActorClass;
///
/// assert_eq!(ActorClass::Cyberdemon.thing_number(), Some(22));
/// ```
#[derive(
    Clone,
    Copy,
    Debug,
    Deserialize,
    Eq,
    Hash,
    Ord,
    PartialEq,
    PartialOrd,
    Serialize,
)]
pub enum ActorClass {
    /// Former human armed with a pistol.
    ZombieMan,
    /// Former human armed with a shotgun.
    ShotgunGuy,
    /// Imp demon.
    DoomImp,
    /// Demon with a melee attack.
    Demon,
    /// Partially invisible demon.
    Spectre,
    /// Floating one-eyed demon.
    Cacodemon,
    /// Baron of Hell.
    BaronOfHell,
    /// Flying lost soul.
    LostSoul,
    /// Spider Mastermind boss.
    SpiderMastermind,
    /// Cyberdemon boss.
    Cyberdemon,
    /// Former human armed with a chaingun.
    ChaingunGuy,
    /// Hell knight. Counts as a Baron for species checks.
    HellKnight,
    /// Wolfenstein SS soldier.
    WolfensteinSS,
    /// Arachnotron.
    Arachnotron,
    /// Mancubus, named Fatso in the original code.
    Fatso,
    /// Pain elemental.
    PainElemental,
    /// Revenant.
    Revenant,
    /// Commander Keen.
    CommanderKeen,
    /// Arch-vile.
    Archvile,
    /// Icon of Sin brain.
    BossBrain,
    /// Explosive barrel.
    ExplosiveBarrel,
    /// Imp fireball.
    DoomImpBall,
    /// Cacodemon fireball.
    CacodemonBall,
    /// Baron fireball.
    BaronBall,
    /// Rocket missile.
    Rocket,
    /// Plasma projectile.
    PlasmaBall,
    /// BFG projectile.
    BfgBall,
    /// BFG spray effect.
    BfgExtra,
    /// Arachnotron plasma projectile.
    ArachnotronPlasma,
    /// Mancubus fireball.
    FatShot,
    /// Revenant homing missile.
    RevenantTracer,
    /// Revenant missile smoke.
    RevenantTracerSmoke,
    /// Arch-vile fire effect.
    ArchvileFire,
    /// Icon of Sin explosion.
    BrainExplosion,
    /// Icon of Sin spawn projectile.
    BossSpit,
    /// Icon of Sin spawn target.
    BossTarget,
    /// Monster spawn projectile.
    SpawnShot,
    /// Monster spawn effect.
    SpawnFire,
    /// Teleport effect.
    TeleportFog,
    /// Bullet impact effect.
    BulletPuff,
    /// Blood effect.
    Blood,
    /// Fist weapon.
    Fist,
    /// Pistol weapon.
    Pistol,
    /// Shotgun weapon.
    Shotgun,
    /// Chaingun weapon.
    Chaingun,
    /// Rocket launcher weapon.
    RocketLauncher,
    /// Plasma rifle weapon.
    PlasmaRifle,
    /// BFG 9000 weapon.
    Bfg9000,
    /// Chainsaw weapon.
    Chainsaw,
    /// Super shotgun weapon.
    SuperShotgun,
    /// The player's body. Redlink moves the player itself; the class gives
    /// its sprite states to the cast call.
    DoomPlayer,
    /// A thing that Redlink's rules never name, such as a torch, by its
    /// number in DeHackEd.
    Thing(u32),
    /// The incinerator in hand. What lies on the map is a [`Self::Thing`].
    Incinerator,
    /// The calamity blade in hand, likewise.
    CalamityBlade,
    /// The weapon in hand that a patch [adds](WeaponType::Added) at this place.
    AddedWeapon(u8),
}

impl ActorClass {
    /// The class this one counts as when sparing its own kind from missiles:
    /// hell knights count as barons of Hell. See the [example](crate::actors).
    #[must_use]
    pub const fn species(self) -> Self {
        match self {
            Self::HellKnight => Self::BaronOfHell,
            class => class,
        }
    }

    /// Its thing number, as in DeHackEd's `Thing` blocks; `None` for the
    /// weapons no map holds and for the boss brain's explosion, which the
    /// original makes from a rocket.
    ///
    /// ```
    /// use redlink_definitions::actors::ActorClass;
    ///
    /// assert_eq!(ActorClass::DoomImp.thing_number(), Some(12));
    /// assert_eq!(ActorClass::Thing(80).thing_number(), Some(80));
    /// assert_eq!(ActorClass::Fist.thing_number(), None);
    /// ```
    #[must_use]
    pub const fn thing_number(self) -> Option<u32> {
        Some(match self {
            Self::ZombieMan => 2,
            Self::ShotgunGuy => 3,
            Self::DoomImp => 12,
            Self::Demon => 13,
            Self::Spectre => 14,
            Self::Cacodemon => 15,
            Self::BaronOfHell => 16,
            Self::LostSoul => 19,
            Self::SpiderMastermind => 20,
            Self::Cyberdemon => 22,
            Self::ChaingunGuy => 11,
            Self::HellKnight => 18,
            Self::WolfensteinSS => 24,
            Self::Arachnotron => 21,
            Self::Fatso => 9,
            Self::PainElemental => 23,
            Self::Revenant => 6,
            Self::CommanderKeen => 25,
            Self::Archvile => 4,
            Self::BossBrain => 26,
            Self::ExplosiveBarrel => 31,
            Self::DoomImpBall => 32,
            Self::CacodemonBall => 33,
            Self::BaronBall => 17,
            Self::Rocket => 34,
            Self::PlasmaBall => 35,
            Self::BfgBall => 36,
            Self::BfgExtra => 43,
            Self::ArachnotronPlasma => 37,
            Self::FatShot => 10,
            Self::RevenantTracer => 7,
            Self::RevenantTracerSmoke => 8,
            Self::ArchvileFire => 5,
            Self::BossSpit => 27,
            Self::BossTarget => 28,
            Self::SpawnShot => 29,
            Self::SpawnFire => 30,
            Self::TeleportFog => 40,
            Self::BulletPuff => 38,
            Self::Blood => 39,
            Self::Shotgun => 78,
            Self::Chaingun => 74,
            Self::RocketLauncher => 76,
            Self::PlasmaRifle => 77,
            Self::Bfg9000 => 73,
            Self::Chainsaw => 75,
            Self::SuperShotgun => 79,
            Self::DoomPlayer => 1,
            Self::Thing(number) => number,
            Self::Fist
            | Self::Pistol
            | Self::Incinerator
            | Self::CalamityBlade
            | Self::AddedWeapon(_)
            | Self::BrainExplosion => return None,
        })
    }
}

/// Classic actor flags used by these definitions, named as in DECORATE. Saved
/// as one number.
#[derive(
    Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize,
)]
#[serde(from = "u64", into = "u64")]
pub struct ActorFlags {
    /// Blocks movement through this actor.
    pub solid: bool,
    /// Can be targeted and damaged.
    pub shootable: bool,
    /// Contributes to the level kill count.
    pub count_kill: bool,
    /// Can adjust altitude to follow a target.
    pub float: bool,
    /// Ignores gravity.
    pub no_gravity: bool,
    /// Uses the partially invisible appearance.
    pub shadow: bool,
    /// Moves and collides as a projectile.
    pub missile: bool,
    /// Excluded from blockmap searches.
    pub no_blockmap: bool,
    /// Can cross steep drops.
    pub dropoff: bool,
    /// Hangs from the ceiling when spawned on a map.
    pub spawn_ceiling: bool,
    /// Hidden and outside every sector, so it is never drawn. Source:
    /// `MF_NOSECTOR`.
    pub no_sector: bool,
    /// Moves through walls and bodies. Source: `MF_NOCLIP`.
    pub no_clip: bool,
    /// Bullets leave a puff on it instead of blood. Source: `MF_NOBLOOD`.
    pub no_blood: bool,
    /// Touching it picks it up. Source: `MF_SPECIAL`.
    pub special: bool,
    /// Bounces off floors and ceilings and, unless a missile, off walls.
    /// Source: MBF's `MF_BOUNCES`.
    pub bounces: bool,
    /// Dies when something solid touches it. Source: MBF's `MF_TOUCHY`.
    pub touchy: bool,
    /// Fights for the player. Source: MBF's `MF_FRIEND`.
    pub friend: bool,
    /// Drawn mixed with what is behind it, unless `shadow` is set. Source:
    /// Boom's `MF_TRANSLUCENT`.
    pub translucent: bool,
    /// The player whose colors it is drawn in, from 1 to 3, where the first
    /// one is 0 and changes nothing. Source: `MF_TRANSLATION`, two bits.
    pub player_colors: u8,
    /// Those of MBF21, a word of their own.
    pub mbf21: Mbf21Flags,
    /// Those of ID24, a word of their own.
    pub id24: Id24Flags,
}

const VANILLA: CompatibilityStandard = CompatibilityStandard::Vanilla;
const BOOM: CompatibilityStandard = CompatibilityStandard::Boom;
const MBF: CompatibilityStandard = CompatibilityStandard::Mbf;

/// The names patches give the flags, by bit, and what introduced each.
const FLAG_BITS: [(&str, u32, CompatibilityStandard); 33] = [
    ("SPECIAL", 0x1, VANILLA),
    ("SOLID", 0x2, VANILLA),
    ("SHOOTABLE", 0x4, VANILLA),
    ("NOSECTOR", 0x8, VANILLA),
    ("NOBLOCKMAP", 0x10, VANILLA),
    ("AMBUSH", 0x20, VANILLA),
    ("JUSTHIT", 0x40, VANILLA),
    ("JUSTATTACKED", 0x80, VANILLA),
    ("SPAWNCEILING", 0x100, VANILLA),
    ("NOGRAVITY", 0x200, VANILLA),
    ("DROPOFF", 0x400, VANILLA),
    ("PICKUP", 0x800, VANILLA),
    ("NOCLIP", 0x1000, VANILLA),
    ("SLIDE", 0x2000, VANILLA),
    ("FLOAT", 0x4000, VANILLA),
    ("TELEPORT", 0x8000, VANILLA),
    ("MISSILE", 0x1_0000, VANILLA),
    ("DROPPED", 0x2_0000, VANILLA),
    ("SHADOW", 0x4_0000, VANILLA),
    ("NOBLOOD", 0x8_0000, VANILLA),
    ("CORPSE", 0x10_0000, VANILLA),
    ("INFLOAT", 0x20_0000, VANILLA),
    ("COUNTKILL", 0x40_0000, VANILLA),
    ("COUNTITEM", 0x80_0000, VANILLA),
    ("SKULLFLY", 0x100_0000, VANILLA),
    ("NOTDMATCH", 0x200_0000, VANILLA),
    ("TRANSLATION", 0x400_0000, VANILLA),
    ("TRANSLATION1", 0x400_0000, VANILLA),
    ("TRANSLATION2", 0x800_0000, VANILLA),
    ("TOUCHY", 0x1000_0000, MBF),
    ("BOUNCES", 0x2000_0000, MBF),
    ("FRIEND", 0x4000_0000, MBF),
    ("TRANSLUCENT", 0x8000_0000, BOOM),
];

impl ActorFlags {
    /// These flags with those of the original taken from `bits`, numbered as
    /// in its `mobjflag_t`. Bits for flags without a field have no effect.
    ///
    /// ```
    /// use redlink_definitions::actors::ActorFlags;
    ///
    /// let flags = ActorFlags { float: true, ..ActorFlags::default() };
    /// let changed = flags.with_bits(0x2 | 0x4 | 0x200);
    /// assert!(changed.solid && changed.shootable && changed.no_gravity);
    /// assert!(!changed.float);
    /// ```
    #[must_use]
    pub const fn with_bits(self, bits: u32) -> Self {
        Self {
            special: bits & 0x1 != 0,
            solid: bits & 0x2 != 0,
            shootable: bits & 0x4 != 0,
            no_sector: bits & 0x8 != 0,
            no_blockmap: bits & 0x10 != 0,
            spawn_ceiling: bits & 0x100 != 0,
            no_gravity: bits & 0x200 != 0,
            dropoff: bits & 0x400 != 0,
            no_clip: bits & 0x1000 != 0,
            float: bits & 0x4000 != 0,
            missile: bits & 0x1_0000 != 0,
            shadow: bits & 0x4_0000 != 0,
            no_blood: bits & 0x8_0000 != 0,
            count_kill: bits & 0x40_0000 != 0,
            touchy: bits & 0x1000_0000 != 0,
            bounces: bits & 0x2000_0000 != 0,
            friend: bits & 0x4000_0000 != 0,
            translucent: bits & 0x8000_0000 != 0,
            player_colors: ((bits >> PLAYER_COLORS_SHIFT) & 3) as u8,
            mbf21: self.mbf21,
            id24: self.id24,
        }
    }

    /// The bits of the original's flags, as [`Self::with_bits`] takes them.
    ///
    /// ```
    /// use redlink_definitions::actors::ActorFlags;
    ///
    /// let flags = ActorFlags::default().with_bits(0x2 | 0x4);
    /// assert_eq!(flags.bits(), 0x6);
    /// ```
    #[must_use]
    pub fn bits(self) -> u32 {
        low_word(u64::from(self))
    }

    /// The bit of the flag with this name, for [`Self::with_bits`]. Source:
    /// the names of Boom's extended DeHackEd patches, with MBF's flags.
    ///
    /// ```
    /// use redlink_definitions::actors::ActorFlags;
    ///
    /// assert_eq!(ActorFlags::bit("SOLID"), Some(0x2));
    /// assert_eq!(ActorFlags::bit("solid"), Some(0x2));
    /// assert_eq!(ActorFlags::bit("LIQUID"), None);
    /// ```
    #[must_use]
    pub fn bit(name: &str) -> Option<u32> {
        FLAG_BITS
            .iter()
            .find(|(known, ..)| known.eq_ignore_ascii_case(name))
            .map(|&(_, bit, _)| bit)
    }

    /// The names of the flags in `bits` that `standard` does not have yet,
    /// each with its bit.
    ///
    /// ```
    /// use redlink_definitions::CompatibilityStandard;
    /// use redlink_definitions::actors::ActorFlags;
    ///
    /// let newer = |standard| -> Vec<_> {
    ///     ActorFlags::newer_than(standard, 0x2 | 0x2000_0000).collect()
    /// };
    /// assert_eq!(newer(CompatibilityStandard::Boom), [("BOUNCES", 0x2000_0000)]);
    /// assert!(newer(CompatibilityStandard::Mbf).is_empty());
    /// ```
    pub fn newer_than(
        standard: CompatibilityStandard,
        bits: u32,
    ) -> impl Iterator<Item = (&'static str, u32)> {
        FLAG_BITS
            .iter()
            .filter(move |(_, bit, origin)| {
                bits & bit != 0 && !standard.includes(*origin)
            })
            .map(|&(name, bit, _)| (name, bit))
    }
}

/// The lower of the two bits that give the colors of a player. Source:
/// `MF_TRANSSHIFT`.
const PLAYER_COLORS_SHIFT: u32 = 26;

/// How far the flags of MBF21 are shifted in a saved number, above the 32 of
/// the original.
const MBF21_SHIFT: u32 = 32;

fn low_word(bits: u64) -> u32 {
    u32::try_from(bits & u64::from(u32::MAX)).unwrap_or_default()
}

impl From<ActorFlags> for u64 {
    fn from(flags: ActorFlags) -> Self {
        [
            (flags.special, 0x1),
            (flags.solid, 0x2),
            (flags.shootable, 0x4),
            (flags.no_sector, 0x8),
            (flags.no_blockmap, 0x10),
            (flags.spawn_ceiling, 0x100),
            (flags.no_gravity, 0x200),
            (flags.dropoff, 0x400),
            (flags.no_clip, 0x1000),
            (flags.float, 0x4000),
            (flags.missile, 0x1_0000),
            (flags.shadow, 0x4_0000),
            (flags.no_blood, 0x8_0000),
            (flags.count_kill, 0x40_0000),
            (flags.touchy, 0x1000_0000),
            (flags.bounces, 0x2000_0000),
            (flags.friend, 0x4000_0000),
            (flags.translucent, 0x8000_0000),
        ]
        .into_iter()
        .filter(|&(set, _)| set)
        .fold(
            u64::from(flags.mbf21.bits()) << MBF21_SHIFT
                | u64::from(flags.player_colors & 3) << PLAYER_COLORS_SHIFT,
            |bits, (_, bit)| bits | bit,
        )
    }
}

impl From<u64> for ActorFlags {
    fn from(bits: u64) -> Self {
        let mbf21 = Mbf21Flags::from_bits(low_word(bits >> MBF21_SHIFT));
        Self { mbf21, ..Self::default() }.with_bits(low_word(bits))
    }
}

#[cfg(test)]
mod tests;
