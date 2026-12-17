//! Actor definitions: properties, flags and labeled state sequences.
//! Action function behavior lives in the engine. Terms follow
//! `docs/glossary.md`.

mod boss_death;
mod doom;

pub use boss_death::{
    BossDeathEffect, BossDeathSpecial, KEEN_DEATH_EFFECT, boss_death_specials,
};
pub use doom::doom_actor;

/// Actor classes, named by their community class names.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum ActorClass {
    ZombieMan,
    ShotgunGuy,
    DoomImp,
    Demon,
    Spectre,
    Cacodemon,
    BaronOfHell,
    LostSoul,
    SpiderMastermind,
    Cyberdemon,
    ChaingunGuy,
    HellKnight,
    WolfensteinSS,
    Arachnotron,
    Fatso,
    PainElemental,
    Revenant,
    CommanderKeen,
    Archvile,
    BossBrain,
    ExplosiveBarrel,
    DoomImpBall,
    CacodemonBall,
    BaronBall,
    Rocket,
    PlasmaBall,
    BfgBall,
    BfgExtra,
    ArachnotronPlasma,
    FatShot,
    RevenantTracer,
    RevenantTracerSmoke,
    ArchvileFire,
    BrainExplosion,
    BossSpit,
    BossTarget,
    SpawnShot,
    SpawnFire,
    TeleportFog,
    BulletPuff,
    Blood,
    Fist,
    Pistol,
    Shotgun,
    Chaingun,
    RocketLauncher,
    PlasmaRifle,
    Bfg9000,
    Chainsaw,
    SuperShotgun,
    /// The player's body. Redlink moves the player itself; the class gives
    /// its sprite states to the cast call.
    DoomPlayer,
}

impl ActorClass {
    #[must_use]
    pub const fn definition(self) -> &'static ActorDefinition {
        doom::definition(self)
    }

    /// The class this one counts as when sparing its own kind from
    /// missiles: hell knights count as barons of Hell.
    #[must_use]
    pub const fn species(self) -> Self {
        match self {
            Self::HellKnight => Self::BaronOfHell,
            class => class,
        }
    }
}

/// Properties, flags and states of one actor class.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ActorDefinition {
    pub class: ActorClass,
    /// Editor number of the map things that spawn it; `None` for actors
    /// spawned only at runtime.
    pub editor_number: Option<u16>,
    pub health: u16,
    /// Map units.
    pub radius: u8,
    /// Map units.
    pub height: u8,
    /// Map units per chase step for monsters, per tic for missiles.
    pub speed: u8,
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
    pub flags: ActorFlags,
    /// Editor number of the item spawned where it dies.
    pub drop_item: Option<u16>,
    /// Speed with fast monsters, as on Nightmare, if it differs. DECORATE:
    /// `FastSpeed`.
    pub fast_speed: Option<u8>,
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
    pub states: WeaponStates,
}

/// Classic ammunition types. Source: `ammotype_t`.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum AmmoType {
    Bullets,
    Shells,
    Rockets,
    Cells,
}

/// The player's weapons. Source: `weapontype_t`; DECORATE: the weapon
/// class names.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum WeaponType {
    Fist,
    Pistol,
    Shotgun,
    Chaingun,
    RocketLauncher,
    PlasmaRifle,
    Bfg9000,
    Chainsaw,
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

    /// The class holding this weapon's states.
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
    pub select: StateSequence,
    pub deselect: StateSequence,
    pub ready: StateSequence,
    pub fire: StateSequence,
    /// The muzzle flash drawn over the weapon.
    pub flash: Option<StateSequence>,
}

impl WeaponStates {
    /// Every defined sequence, starting with `Select`.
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
    pub solid: bool,
    pub shootable: bool,
    pub count_kill: bool,
    pub float: bool,
    pub no_gravity: bool,
    pub shadow: bool,
    pub missile: bool,
    pub no_blockmap: bool,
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
    pub spawn: StateSequence,
    pub see: Option<StateSequence>,
    pub melee: Option<StateSequence>,
    pub missile: Option<StateSequence>,
    pub pain: Option<StateSequence>,
    pub death: Option<StateSequence>,
    pub xdeath: Option<StateSequence>,
    /// Rising from a corpse the arch-vile can raise. Source: `raisestate`.
    pub raise: Option<StateSequence>,
    /// The arch-vile's healing after it raises a corpse. Source:
    /// `S_VILE_HEAL1`.
    pub heal: Option<StateSequence>,
}

impl ActorStates {
    /// The `Crush` sequence, for actors that can die.
    #[must_use]
    pub fn crush(&self) -> Option<&'static StateSequence> {
        self.death.is_some().then_some(&doom::GIBS)
    }

    /// Every defined sequence, starting with `Spawn`.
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
    Spawn,
    See,
    Melee,
    Missile,
    Pain,
    Death,
    XDeath,
    Raise,
    Heal,
    Select,
    Deselect,
    Ready,
    Fire,
    Flash,
    /// The gibs a corpse becomes when a moving sector crushes it, shared by
    /// every actor with a `Death` sequence. Source: `S_GIBS`.
    Crush,
}

/// The states under one label and the flow control after the last one.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StateSequence {
    pub states: &'static [States],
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
    Goto { label: StateLabel, offset: u8 },
    /// Remove the actor, unless its last state lasts forever.
    Stop,
}

/// Classic action functions, named as in DEHACKED/BEX codepointers, without
/// the `A_` prefix.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActionFunction {
    Look,
    Chase,
    FaceTarget,
    PosAttack,
    SPosAttack,
    TroopAttack,
    SargAttack,
    HeadAttack,
    BruisAttack,
    SkullAttack,
    CyberAttack,
    SpidRefire,
    CPosAttack,
    CPosRefire,
    BspiAttack,
    BabyMetal,
    FatRaise,
    FatAttack1,
    FatAttack2,
    FatAttack3,
    PainAttack,
    PainDie,
    SkelWhoosh,
    SkelFist,
    SkelMissile,
    Tracer,
    KeenDie,
    VileChase,
    VileStart,
    VileTarget,
    VileAttack,
    StartFire,
    Fire,
    FireCrackle,
    BrainScream,
    BrainExplode,
    BrainDie,
    BrainAwake,
    BrainSpit,
    SpawnSound,
    SpawnFly,
    Metal,
    Hoof,
    Pain,
    Scream,
    XScream,
    PlayerScream,
    Fall,
    BossDeath,
    Explode,
    WeaponReady,
    Lower,
    Raise,
    ReFire,
    Punch,
    FirePistol,
    FireShotgun,
    FireCGun,
    FireShotgun2,
    CheckReload,
    OpenShotgun2,
    LoadShotgun2,
    CloseShotgun2,
    Saw,
    FireMissile,
    FirePlasma,
    FireBfg,
    BfgSound,
    BfgSpray,
    GunFlash,
    Light1,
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
    /// bullet puff or blood where it hits.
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

    /// Classes this action function spawns.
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
    /// Classes this actor's or weapon's action functions spawn, each
    /// followed by every class it spawns in turn, without repeats.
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
