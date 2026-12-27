//! Actor definitions: properties, flags and labeled state sequences.
//! Action function behavior lives in the engine. Terms follow
//! `docs/glossary.md`.
//!
//! ```
//! use redlink_definitions::actors::{ActorClass, AmmoType, WeaponType};
//!
//! let pistol = WeaponType::Pistol.class().definition();
//! assert_eq!(pistol.weapon.and_then(|w| w.ammo_type), Some(AmmoType::Bullets));
//! assert_eq!(ActorClass::HellKnight.species(), ActorClass::BaronOfHell);
//! ```
//!
//! From a map thing to its states, and to everything the actor can bring into
//! play, for example to load the pictures beforehand:
//!
//! ```
//! use redlink_definitions::actors::{ActorClass, doom_actor};
//!
//! let imp = doom_actor(3001).ok_or("no imp")?;
//! assert_eq!(imp.class, ActorClass::DoomImp);
//! assert_eq!(imp.states.sequences().next(), Some(&imp.states.spawn));
//! assert!(imp.states.crush().is_some());
//! assert!(imp.spawned_classes().contains(&ActorClass::DoomImpBall));
//! # Ok::<(), &'static str>(())
//! ```

use serde::{Deserialize, Serialize};

mod actions;
mod boss_death;
mod doom;
mod states;
mod weapons;

pub use actions::{ActionFunction, SPAWN_FLY_MONSTERS};
pub use boss_death::{
    BossDeathEffect, BossDeathSpecial, KEEN_DEATH_EFFECT, boss_death_specials,
};
pub use doom::doom_actor;
pub use states::{ActorStates, FlowControl, StateLabel, StateSequence, States};
pub use weapons::{
    AmmoType, WEAPONS, WeaponDefinition, WeaponStates, WeaponType,
};

/// Actor classes, named by their community class names.
///
/// Sounds are looked up by the event that plays them:
///
/// ```
/// use redlink_definitions::SoundEffect;
/// use redlink_definitions::actors::ActorClass;
///
/// let demon = ActorClass::Demon;
/// assert_eq!(demon.sight_sound(), Some(SoundEffect::Monster("DSSGTSIT")));
/// assert_eq!(demon.attack_sound(), Some(SoundEffect::Monster("DSSGTATK")));
/// assert_eq!(demon.active_sound(), Some(SoundEffect::Monster("DSDMACT")));
/// assert_eq!(demon.pain_sound(), Some(SoundEffect::Monster("DSDMPAIN")));
/// assert_eq!(demon.death_sound(), Some(SoundEffect::Monster("DSSGTDTH")));
///
/// // An imp picks one of several, where a demon always plays the same.
/// assert_eq!(ActorClass::DoomImp.sight_variants().len(), 2);
/// assert_eq!(ActorClass::DoomImp.death_variants().len(), 2);
/// assert!(demon.sight_variants().is_empty());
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
    #[must_use]
    /// Borrows the shared properties and state sequences of this class.
    /// See the [example](crate::actors).
    pub const fn definition(self) -> &'static ActorDefinition {
        doom::definition(self)
    }

    /// The class this one counts as when sparing its own kind from missiles:
    /// hell knights count as barons of Hell. See the [example](crate::actors).
    #[must_use]
    pub const fn species(self) -> Self {
        match self {
            Self::HellKnight => Self::BaronOfHell,
            class => class,
        }
    }

    // Classic lump identifiers from mobjinfo and S_sfx.
    fn sounds(self) -> [Option<&'static str>; 3] {
        match self {
            Self::ZombieMan => {
                [Some("DSPOSIT1"), Some("DSPOPAIN"), Some("DSPODTH1")]
            }
            Self::ShotgunGuy => {
                [Some("DSPOSIT2"), Some("DSPOPAIN"), Some("DSPODTH2")]
            }
            Self::ChaingunGuy => {
                [Some("DSPOSIT2"), Some("DSPOPAIN"), Some("DSPODTH2")]
            }
            Self::DoomImp => {
                [Some("DSBGSIT1"), Some("DSPOPAIN"), Some("DSBGDTH1")]
            }
            Self::Demon => {
                [Some("DSSGTSIT"), Some("DSDMPAIN"), Some("DSSGTDTH")]
            }
            Self::Spectre => {
                [Some("DSSGTSIT"), Some("DSDMPAIN"), Some("DSSGTDTH")]
            }
            Self::Cacodemon => {
                [Some("DSCACSIT"), Some("DSDMPAIN"), Some("DSCACDTH")]
            }
            Self::BaronOfHell => {
                [Some("DSBRSSIT"), Some("DSDMPAIN"), Some("DSBRSDTH")]
            }
            Self::HellKnight => {
                [Some("DSKNTSIT"), Some("DSDMPAIN"), Some("DSKNTDTH")]
            }
            Self::LostSoul => [None, Some("DSDMPAIN"), Some("DSFIRXPL")],
            Self::SpiderMastermind => {
                [Some("DSSPISIT"), Some("DSDMPAIN"), Some("DSSPIDTH")]
            }
            Self::Cyberdemon => {
                [Some("DSCYBSIT"), Some("DSDMPAIN"), Some("DSCYBDTH")]
            }
            Self::WolfensteinSS => {
                [Some("DSSSSIT"), Some("DSPOPAIN"), Some("DSSSDTH")]
            }
            Self::Arachnotron => {
                [Some("DSBSPSIT"), Some("DSDMPAIN"), Some("DSBSPDTH")]
            }
            Self::Fatso => {
                [Some("DSMANSIT"), Some("DSMNPAIN"), Some("DSMANDTH")]
            }
            Self::PainElemental => {
                [Some("DSPESIT"), Some("DSPEPAIN"), Some("DSPEDTH")]
            }
            Self::Revenant => {
                [Some("DSSKESIT"), Some("DSPOPAIN"), Some("DSSKEDTH")]
            }
            Self::Archvile => {
                [Some("DSVILSIT"), Some("DSVIPAIN"), Some("DSVILDTH")]
            }
            Self::CommanderKeen => [None, Some("DSKEENPN"), Some("DSKEENDT")],
            Self::DoomImpBall
            | Self::CacodemonBall
            | Self::BaronBall
            | Self::FatShot => [Some("DSFIRSHT"), None, Some("DSFIRXPL")],
            Self::RevenantTracer => [Some("DSSKEATK"), None, Some("DSBAREXP")],
            Self::Rocket => [Some("DSRLAUNC"), None, Some("DSBAREXP")],
            Self::ExplosiveBarrel => [None, None, Some("DSBAREXP")],
            Self::PlasmaBall | Self::ArachnotronPlasma => {
                [Some("DSPLASMA"), None, Some("DSFIRXPL")]
            }
            Self::BfgBall => [None, None, Some("DSRXPLOD")],
            Self::SpawnShot => [Some("DSBOSPIT"), None, Some("DSFIRXPL")],
            _ => [None; 3],
        }
    }

    /// Classic digital sight sound, if this actor has one.
    /// See the [example](Self).
    #[must_use]
    pub fn sight_sound(self) -> Option<crate::SoundEffect> {
        let [sight, _, _] = self.sounds();
        sight.map(crate::SoundEffect::Monster)
    }

    /// Lumps of the classic sight sound that `A_Look` picks from at random,
    /// indexed by a gameplay random byte modulo the count. Empty when the sound
    /// is fixed. See the [example](Self).
    #[must_use]
    pub const fn sight_variants(self) -> &'static [&'static str] {
        match self {
            Self::ZombieMan | Self::ShotgunGuy | Self::ChaingunGuy => {
                &["DSPOSIT1", "DSPOSIT2", "DSPOSIT3"]
            }
            Self::DoomImp => &["DSBGSIT1", "DSBGSIT2"],
            _ => &[],
        }
    }

    /// Lumps of the classic death sound that `A_Scream` picks from at random,
    /// indexed by a gameplay random byte modulo the count. Empty when the sound
    /// is fixed. See the [example](Self).
    #[must_use]
    pub const fn death_variants(self) -> &'static [&'static str] {
        match self {
            Self::ZombieMan | Self::ShotgunGuy | Self::ChaingunGuy => {
                &["DSPODTH1", "DSPODTH2", "DSPODTH3"]
            }
            Self::DoomImp => &["DSBGDTH1", "DSBGDTH2"],
            _ => &[],
        }
    }

    /// Whether the sight and death sounds play centered at full volume, as
    /// `A_Look` and `A_Scream` do for the Spider Mastermind and Cyberdemon.
    /// See the [example](Self).
    #[must_use]
    pub const fn sounds_at_full_volume(self) -> bool {
        matches!(self, Self::SpiderMastermind | Self::Cyberdemon)
    }

    /// Classic digital pain sound, if this actor has one.
    /// See the [example](Self).
    #[must_use]
    pub fn pain_sound(self) -> Option<crate::SoundEffect> {
        let [_, pain, _] = self.sounds();
        pain.map(crate::SoundEffect::Monster)
    }

    /// Classic digital death sound, if this actor has one.
    /// See the [example](Self).
    #[must_use]
    pub fn death_sound(self) -> Option<crate::SoundEffect> {
        let [_, _, death] = self.sounds();
        death.map(crate::SoundEffect::Monster)
    }

    /// Classic sound occasionally played while chasing.
    /// See the [example](Self).
    #[must_use]
    pub const fn active_sound(self) -> Option<crate::SoundEffect> {
        let lump = match self {
            Self::ZombieMan
            | Self::ShotgunGuy
            | Self::ChaingunGuy
            | Self::WolfensteinSS
            | Self::Fatso => "DSPOSACT",
            Self::Archvile => "DSVILACT",
            Self::Revenant => "DSSKEACT",
            Self::DoomImp => "DSBGACT",
            Self::Arachnotron => "DSBSPACT",
            Self::Demon
            | Self::Spectre
            | Self::Cacodemon
            | Self::BaronOfHell
            | Self::HellKnight
            | Self::LostSoul
            | Self::SpiderMastermind
            | Self::Cyberdemon
            | Self::PainElemental => "DSDMACT",
            _ => return None,
        };
        Some(crate::SoundEffect::Monster(lump))
    }

    /// Classic `attacksound` of a class that also has a melee state, which
    /// `A_Chase` plays on entering melee range. See the [example](Self).
    #[must_use]
    pub const fn attack_sound(self) -> Option<crate::SoundEffect> {
        let lump = match self {
            Self::Demon | Self::Spectre => "DSSGTATK",
            _ => return None,
        };
        Some(crate::SoundEffect::Monster(lump))
    }
}

/// Properties, flags and states of one actor class.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ActorDefinition {
    /// Class that owns these properties.
    pub class: ActorClass,
    /// Editor number of the map things that spawn it; `None` for actors
    /// spawned only at runtime.
    pub editor_number: Option<u16>,
    /// Hit points at spawn.
    pub health: u16,
    /// Map units.
    pub radius: u8,
    /// Map units.
    pub height: u8,
    /// Map units per chase step for monsters, per tic for missiles.
    pub speed: u8,
    /// Mass used to compute thrust from damage.
    pub mass: u16,
    /// Missile impact damage multiplier.
    pub damage: u8,
    /// Chance out of 256 that damage sends it to its Pain state.
    pub pain_chance: u16,
    /// Tics before a woken monster may attack.
    pub reaction_time: u8,
    /// Highest chance out of 256 of not firing a missile attack, however far
    /// the target is. DECORATE: `MinMissileChance`.
    pub min_missile_chance: u8,
    /// Distance within which a monster with a melee attack holds its
    /// missile attack; 0 for none. DECORATE: `MeleeThreshold`.
    pub melee_threshold: u16,
    /// Distance beyond which a monster holds its missile attack; 0 for
    /// none. DECORATE: `MaxTargetRange`.
    pub max_target_range: u16,
    /// Collision, movement and targeting behavior.
    pub flags: ActorFlags,
    /// Editor number of the item spawned where it dies.
    pub drop_item: Option<u16>,
    /// Speed with fast monsters, as on Nightmare, if it differs. DECORATE:
    /// `FastSpeed`.
    pub fast_speed: Option<u8>,
    /// State sequences for this actor in the world.
    pub states: ActorStates,
    /// Present for weapon classes.
    pub weapon: Option<WeaponDefinition>,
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
}

impl ActorDefinition {
    /// Classes this actor's or weapon's action functions spawn, each followed
    /// by every class it spawns in turn, without repeats.
    /// See the [example](crate::actors).
    #[must_use]
    pub fn spawned_classes(&self) -> Vec<ActorClass> {
        let mut found = Vec::new();
        self.collect_spawned_classes(&mut found);
        found
    }

    fn collect_spawned_classes(&self, found: &mut Vec<ActorClass>) {
        for class in self.directly_spawned_classes() {
            if !found.contains(&class) {
                found.push(class);
                class.definition().collect_spawned_classes(found);
            }
        }
    }

    fn directly_spawned_classes(&self) -> impl Iterator<Item = ActorClass> {
        let weapon_sequences =
            self.weapon.iter().flat_map(|weapon| weapon.states.sequences());
        self.states
            .sequences()
            .chain(weapon_sequences)
            .flat_map(|sequence| sequence.states)
            .filter_map(|states| states.action)
            .flat_map(ActionFunction::spawned_classes)
    }
}

#[cfg(test)]
pub(crate) use tests::labeled;
#[cfg(test)]
mod tests;
