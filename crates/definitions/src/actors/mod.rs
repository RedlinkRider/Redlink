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

mod boss_death;
mod doom;

pub use boss_death::{
    BossDeathEffect, BossDeathSpecial, KEEN_DEATH_EFFECT, boss_death_specials,
};
pub use doom::doom_actor;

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
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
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

/// Ammunition a weapon uses and the states it shows in the player's view.
/// DECORATE: `Weapon.AmmoType1`, `Weapon.AmmoUse1` and the weapon state
/// labels.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WeaponDefinition {
    /// `None` for weapons that use no ammunition.
    pub ammo_type: Option<AmmoType>,
    /// Ammunition used per attack.
    pub ammo_use: u8,
    /// Weapon sequences shown in first-person view.
    pub states: WeaponStates,
}

/// Classic ammunition types. Source: `ammotype_t`.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum AmmoType {
    /// Pistol and chaingun rounds.
    Bullets,
    /// Shotgun shells.
    Shells,
    /// Rocket launcher ammunition.
    Rockets,
    /// Plasma rifle and BFG ammunition.
    Cells,
}

/// The player's weapons. Source: `weapontype_t`; DECORATE: the weapon
/// class names.
///
/// ```
/// use redlink_definitions::actors::{AmmoType, WeaponType};
///
/// let weapon = WeaponType::SuperShotgun;
/// assert_eq!(weapon.ammo_type(), Some(AmmoType::Shells));
/// assert_eq!(WeaponType::Fist.ammo_type(), None);
///
/// let states = weapon.class().definition().weapon.map(|it| it.states);
/// let states = states.ok_or("not a weapon")?;
/// assert_eq!(states.sequences().next(), Some(&states.select));
/// # Ok::<(), &'static str>(())
/// ```
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum WeaponType {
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
}

impl WeaponType {
    /// Every weapon type, in `weapontype_t` order.
    pub const ALL: [Self; 9] = [
        Self::Fist,
        Self::Pistol,
        Self::Shotgun,
        Self::Chaingun,
        Self::RocketLauncher,
        Self::PlasmaRifle,
        Self::Bfg9000,
        Self::Chainsaw,
        Self::SuperShotgun,
    ];

    /// The class holding this weapon's states. See the [example](Self).
    #[must_use]
    pub const fn class(self) -> ActorClass {
        match self {
            Self::Fist => ActorClass::Fist,
            Self::Pistol => ActorClass::Pistol,
            Self::Shotgun => ActorClass::Shotgun,
            Self::Chaingun => ActorClass::Chaingun,
            Self::RocketLauncher => ActorClass::RocketLauncher,
            Self::PlasmaRifle => ActorClass::PlasmaRifle,
            Self::Bfg9000 => ActorClass::Bfg9000,
            Self::Chainsaw => ActorClass::Chainsaw,
            Self::SuperShotgun => ActorClass::SuperShotgun,
        }
    }

    /// The ammunition this weapon uses; `None` for melee weapons.
    /// See the [example](Self).
    #[must_use]
    pub const fn ammo_type(self) -> Option<AmmoType> {
        match self {
            Self::Fist | Self::Chainsaw => None,
            Self::Pistol | Self::Chaingun => Some(AmmoType::Bullets),
            Self::Shotgun | Self::SuperShotgun => Some(AmmoType::Shells),
            Self::RocketLauncher => Some(AmmoType::Rockets),
            Self::PlasmaRifle | Self::Bfg9000 => Some(AmmoType::Cells),
        }
    }
}

/// State sequences of a weapon in the player's view.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WeaponStates {
    /// Raise the newly selected weapon.
    pub select: StateSequence,
    /// Lower the outgoing weapon.
    pub deselect: StateSequence,
    /// Wait for input between attacks.
    pub ready: StateSequence,
    /// Run one attack.
    pub fire: StateSequence,
    /// The muzzle flash drawn over the weapon.
    pub flash: Option<StateSequence>,
}

impl WeaponStates {
    /// Every defined sequence, starting with `Select`.
    /// See the [example](WeaponType).
    pub fn sequences(&self) -> impl Iterator<Item = &StateSequence> {
        [
            Some(&self.select),
            Some(&self.deselect),
            Some(&self.ready),
            Some(&self.fire),
            self.flash.as_ref(),
        ]
        .into_iter()
        .flatten()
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
}

/// State sequences by state label. Absent labels mean the actor has no such
/// behavior, such as a monster without a melee attack or that never gibs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ActorStates {
    /// Initial sequence.
    pub spawn: StateSequence,
    /// Pursuit sequence.
    pub see: Option<StateSequence>,
    /// Close-range attack.
    pub melee: Option<StateSequence>,
    /// Ranged attack.
    pub missile: Option<StateSequence>,
    /// Reaction to damage.
    pub pain: Option<StateSequence>,
    /// Normal death.
    pub death: Option<StateSequence>,
    /// Death from extreme damage.
    pub xdeath: Option<StateSequence>,
    /// Rising from a corpse the arch-vile can raise. Source: `raisestate`.
    pub raise: Option<StateSequence>,
    /// The arch-vile's healing after it raises a corpse. Source:
    /// `S_VILE_HEAL1`.
    pub heal: Option<StateSequence>,
}

impl ActorStates {
    /// The `Crush` sequence, for actors that can die.
    /// See the [example](crate::actors).
    #[must_use]
    pub fn crush(&self) -> Option<&'static StateSequence> {
        self.death.is_some().then_some(&doom::GIBS)
    }

    /// Every defined sequence, starting with `Spawn`.
    /// See the [example](crate::actors).
    pub fn sequences(&self) -> impl Iterator<Item = &StateSequence> {
        [
            Some(&self.spawn),
            self.see.as_ref(),
            self.melee.as_ref(),
            self.missile.as_ref(),
            self.pain.as_ref(),
            self.death.as_ref(),
            self.xdeath.as_ref(),
            self.raise.as_ref(),
            self.heal.as_ref(),
            self.crush(),
        ]
        .into_iter()
        .flatten()
    }
}

/// State labels a sequence can jump to.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StateLabel {
    /// Initial state.
    Spawn,
    /// Pursue a target.
    See,
    /// Attack at close range.
    Melee,
    /// Attack at a distance.
    Missile,
    /// React to damage.
    Pain,
    /// Die normally.
    Death,
    /// Die from extreme damage.
    XDeath,
    /// Return from death.
    Raise,
    /// Resurrect a corpse.
    Heal,
    /// Raise the weapon.
    Select,
    /// Lower the weapon.
    Deselect,
    /// Wait for player input.
    Ready,
    /// Fire the weapon.
    Fire,
    /// Show a muzzle flash.
    Flash,
    /// The gibs a corpse becomes when a moving sector crushes it, shared by
    /// every actor with a `Death` sequence. Source: `S_GIBS`.
    Crush,
}

/// The states under one label and the flow control after the last one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StateSequence {
    /// State lines in playback order.
    pub states: &'static [States],
    /// Transition after the last line.
    pub flow: FlowControl,
}

/// One state per frame letter, sharing sprite, duration, brightness and
/// action function, as in a DECORATE state line such as `POSS AB 10 A_Look`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct States {
    /// Four-character sprite name.
    pub sprite: &'static str,
    /// Frame letters, one state each, in order.
    pub frames: &'static str,
    /// Duration of each state in tics; `-1` lasts forever.
    pub tics: i16,
    /// Full brightness, ignoring sector light.
    pub bright: bool,
    /// Lasts half as long with fast monsters, as on Nightmare. DECORATE:
    /// `Fast`.
    pub fast: bool,
    /// Runs on entering each state.
    pub action: Option<ActionFunction>,
    /// What follows the last frame instead of the next line, as a DECORATE
    /// `Goto` or `Stop` within a sequence.
    pub flow: Option<FlowControl>,
}

/// What follows the last state of a sequence, named as in DECORATE.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FlowControl {
    /// Restart the same sequence.
    Loop,
    /// Continue at `offset` states into the sequence under `label`.
    Goto {
        /// Destination sequence.
        label: StateLabel,
        /// Number of individual frames to skip in the sequence.
        offset: u8,
    },
    /// Remove the actor, unless its last state lasts forever.
    Stop,
}

/// Classic action functions, named as in DEHACKED/BEX codepointers, without
/// the `A_` prefix.
///
/// ```
/// use redlink_definitions::actors::{ActionFunction, ActorClass};
///
/// let attack = ActionFunction::TroopAttack;
/// assert_eq!(attack.missile_class(), Some(ActorClass::DoomImpBall));
/// assert!(!attack.is_hitscan());
///
/// // Bullets leave puffs and blood.
/// let pistol = ActionFunction::FirePistol;
/// assert!(pistol.is_hitscan());
/// assert!(pistol.spawned_classes().any(|it| it == ActorClass::Blood));
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActionFunction {
    /// Search for a player and wake the actor when one is found.
    Look,
    /// Face and move toward the current target, performing the actor's chase behavior.
    Chase,
    /// Turn to face the current target without moving.
    FaceTarget,
    /// Fire the former human's pistol hitscan attack.
    PosAttack,
    /// Fire the former human sergeant's shotgun hitscan attack.
    SPosAttack,
    /// Claw a nearby target or throw an imp fireball.
    TroopAttack,
    /// Perform a demon's melee bite attack.
    SargAttack,
    /// Bite a nearby target or launch a cacodemon fireball.
    HeadAttack,
    /// Claw a nearby target or throw a Baron fireball.
    BruisAttack,
    /// Launch a lost soul into its charge attack.
    SkullAttack,
    /// Fire a cyberdemon rocket.
    CyberAttack,
    /// Decide whether the spider mastermind continues firing.
    SpidRefire,
    /// Fire the chaingun guy's hitscan attack.
    CPosAttack,
    /// Decide whether the chaingun guy continues firing.
    CPosRefire,
    /// Fire an arachnotron plasma projectile.
    BspiAttack,
    /// Play the arachnotron's metal movement sound.
    BabyMetal,
    /// Raise the mancubus weapon and prepare its attack.
    FatRaise,
    /// Fire the mancubus's first volley.
    FatAttack1,
    /// Fire the mancubus's second volley.
    FatAttack2,
    /// Fire the mancubus's third volley.
    FatAttack3,
    /// Spawn a lost soul from the pain elemental.
    PainAttack,
    /// Spawn the pain elemental's death effect and lost souls.
    PainDie,
    /// Play the revenant's melee swing sound.
    SkelWhoosh,
    /// Perform the revenant's melee fist attack.
    SkelFist,
    /// Fire a revenant homing missile.
    SkelMissile,
    /// Steer a revenant homing missile toward its target.
    Tracer,
    /// Trigger Commander Keen's death behavior.
    KeenDie,
    /// Chase using the arch-vile's resurrection behavior.
    VileChase,
    /// Start the arch-vile's fire attack sequence.
    VileStart,
    /// Place arch-vile fire at the target.
    VileTarget,
    /// Damage the target with the arch-vile's fire attack.
    VileAttack,
    /// Start the fire effect's sound and animation.
    StartFire,
    /// Advance the arch-vile fire effect.
    Fire,
    /// Play the fire effect's crackling sound.
    FireCrackle,
    /// Play the Icon of Sin brain's scream.
    BrainScream,
    /// Play the Icon of Sin brain pain sound.
    BrainPain,
    /// Explode the Icon of Sin brain.
    BrainExplode,
    /// Complete the Icon of Sin brain's death sequence.
    BrainDie,
    /// Start the Icon of Sin brain's awakening sequence.
    BrainAwake,
    /// Launch a spawn cube toward a boss target.
    BrainSpit,
    /// Play the monster-spawn sound.
    SpawnSound,
    /// Spawn a monster at the boss target.
    SpawnFly,
    /// Play a metal movement sound.
    Metal,
    /// Play a hoof movement sound.
    Hoof,
    /// Play the actor's pain sound.
    Pain,
    /// Play the actor's death scream.
    Scream,
    /// Play the actor's extreme-death scream.
    XScream,
    /// Play the player's death scream.
    PlayerScream,
    /// Fall after death, becoming a corpse.
    Fall,
    /// Trigger the map's boss-death effect if no matching boss remains.
    BossDeath,
    /// Explode and remove the actor.
    Explode,
    /// Keep the weapon ready and process player weapon input.
    WeaponReady,
    /// Lower the weapon from view.
    Lower,
    /// Raise the weapon into view.
    Raise,
    /// Check whether to continue firing or return to the ready state.
    ReFire,
    /// Perform the player's fist attack.
    Punch,
    /// Fire the player's pistol.
    FirePistol,
    /// Fire the player's shotgun.
    FireShotgun,
    /// Fire the player's chaingun.
    FireCGun,
    /// Fire the player's super shotgun.
    FireShotgun2,
    /// Check whether the super shotgun must reload.
    CheckReload,
    /// Open the super shotgun barrels.
    OpenShotgun2,
    /// Load the super shotgun.
    LoadShotgun2,
    /// Close the super shotgun barrels.
    CloseShotgun2,
    /// Perform the player's chainsaw attack.
    Saw,
    /// Fire the player's rocket launcher.
    FireMissile,
    /// Fire the player's plasma rifle.
    FirePlasma,
    /// Fire the player's BFG 9000.
    FireBfg,
    /// Play the BFG firing sound.
    BfgSound,
    /// Apply the BFG projectile's spray attack.
    BfgSpray,
    /// Set the weapon muzzle-flash state.
    GunFlash,
    /// Set the first weapon light level.
    Light1,
    /// Set the second weapon light level.
    Light2,
}

/// The monsters `A_SpawnFly` can bring at a boss target. Source: the
/// random roll in `A_SpawnFly`.
pub const SPAWN_FLY_MONSTERS: [ActorClass; 11] = [
    ActorClass::DoomImp,
    ActorClass::Demon,
    ActorClass::Spectre,
    ActorClass::PainElemental,
    ActorClass::Cacodemon,
    ActorClass::Archvile,
    ActorClass::Revenant,
    ActorClass::Arachnotron,
    ActorClass::Fatso,
    ActorClass::HellKnight,
    ActorClass::BaronOfHell,
];

impl ActionFunction {
    /// The missile class this action function fires, if any.
    /// See the [example](Self).
    #[must_use]
    pub const fn missile_class(self) -> Option<ActorClass> {
        match self {
            Self::TroopAttack => Some(ActorClass::DoomImpBall),
            Self::HeadAttack => Some(ActorClass::CacodemonBall),
            Self::BruisAttack => Some(ActorClass::BaronBall),
            Self::CyberAttack | Self::FireMissile => Some(ActorClass::Rocket),
            Self::FirePlasma => Some(ActorClass::PlasmaBall),
            Self::FireBfg => Some(ActorClass::BfgBall),
            Self::BspiAttack => Some(ActorClass::ArachnotronPlasma),
            Self::SkelMissile => Some(ActorClass::RevenantTracer),
            Self::FatAttack1 | Self::FatAttack2 | Self::FatAttack3 => {
                Some(ActorClass::FatShot)
            }
            _ => None,
        }
    }

    /// Whether this action function fires a hitscan attack, which leaves a
    /// bullet puff or blood where it hits. See the [example](Self).
    #[must_use]
    pub const fn is_hitscan(self) -> bool {
        matches!(
            self,
            Self::PosAttack
                | Self::SPosAttack
                | Self::CPosAttack
                | Self::FirePistol
                | Self::FireShotgun
                | Self::FireShotgun2
                | Self::FireCGun
                | Self::Punch
                | Self::Saw
        )
    }

    /// Classes this action function spawns. See the [example](Self).
    pub fn spawned_classes(self) -> impl Iterator<Item = ActorClass> {
        let effects: &[ActorClass] = match self {
            _ if self.is_hitscan() => {
                &[ActorClass::BulletPuff, ActorClass::Blood]
            }
            Self::Tracer => {
                &[ActorClass::BulletPuff, ActorClass::RevenantTracerSmoke]
            }
            _ => &[],
        };
        let monster = match self {
            Self::PainAttack | Self::PainDie => Some(ActorClass::LostSoul),
            Self::BrainScream | Self::BrainExplode => {
                Some(ActorClass::BrainExplosion)
            }
            Self::BrainSpit => Some(ActorClass::SpawnShot),
            Self::SpawnSound | Self::SpawnFly => Some(ActorClass::SpawnFire),
            Self::VileTarget => Some(ActorClass::ArchvileFire),
            Self::BfgSpray => Some(ActorClass::BfgExtra),
            _ => None,
        };
        let brought: &[ActorClass] = match self {
            Self::SpawnFly => &SPAWN_FLY_MONSTERS,
            _ => &[],
        };
        self.missile_class()
            .into_iter()
            .chain(monster)
            .chain(effects.iter().copied())
            .chain(brought.iter().copied())
    }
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
mod tests;

/// Weapon classes whose pictures are loaded.
pub const WEAPONS: [ActorClass; 9] = [
    ActorClass::Fist,
    ActorClass::Pistol,
    ActorClass::Shotgun,
    ActorClass::Chaingun,
    ActorClass::RocketLauncher,
    ActorClass::PlasmaRifle,
    ActorClass::Bfg9000,
    ActorClass::Chainsaw,
    ActorClass::SuperShotgun,
];
