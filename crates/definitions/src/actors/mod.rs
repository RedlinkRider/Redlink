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

mod actions;
mod boss_death;
mod states;
mod weapons;

pub use actions::{ActionFunction, SPAWN_FLY_MONSTERS};
pub use boss_death::{
    BossDeathEffect, BossDeathSpecial, KEEN_DEATH_EFFECT, boss_death_specials,
};
pub use states::StateLabel;
pub use weapons::{AmmoType, WEAPONS, WeaponType};

/// Actor classes, named by their community class names.
///
/// ```
/// use redlink_definitions::actors::ActorClass;
///
/// assert!(ActorClass::Cyberdemon.sounds_at_full_volume());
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

    /// Whether the sight and death sounds play centered at full volume, as
    /// `A_Look` and `A_Scream` do for the Spider Mastermind and Cyberdemon.
    /// See the [example](Self).
    #[must_use]
    pub const fn sounds_at_full_volume(self) -> bool {
        matches!(self, Self::SpiderMastermind | Self::Cyberdemon)
    }
}

/// Classic actor flags used by these definitions, named as in DECORATE.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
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
    /// Halves the distance that lowers missile attack chances.
    pub missile_more: bool,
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
}

#[cfg(test)]
mod tests;
