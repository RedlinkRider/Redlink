//! Action functions and what each brings into play.

use serde::Deserialize;
use serde::de::IntoDeserializer;
use serde::de::value::{Error, StringDeserializer};

use super::ActorClass;
use crate::CompatibilityStandard;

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
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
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
    /// Turn the weapon light off.
    Light0,
    /// Set the first weapon light level.
    Light1,
    /// Set the second weapon light level.
    Light2,
    /// Explode with the thing's own damage as the splash damage.
    Detonate,
    /// Spawn the thing numbered `misc1`, `misc2` map units higher.
    Spawn,
    /// Turn by `misc1` degrees.
    Turn,
    /// Face `misc1` degrees.
    Face,
    /// Hit a target in melee range for `misc1` damage, with the sound
    /// numbered `misc2`.
    Scratch,
    /// Play the sound numbered `misc1`, at full volume everywhere unless
    /// `misc2` is 0.
    PlaySound,
    /// Enter the state numbered `misc1` in `misc2` of 256 cases.
    RandomJump,
    /// Die at once.
    Die,
    /// Do what a line with the special `misc1` and the tag `misc2` does when
    /// the player uses or crosses it.
    LineEffect,
    /// Explode and throw up a cloud of the mancubus's fireballs, which fall:
    /// one for every 8 units up to the thing's own damage, both ways along x
    /// and y. `misc1` is how high they are aimed for each unit outward and
    /// `misc2` how much of their speed they keep, in 65536ths; 4 and a half
    /// unless above 0.
    Mushroom,
    /// Hit the target in melee range: damage, sides of the die it is rolled
    /// with, sound and reach.
    MonsterMeleeAttack,
    /// Fire bullets at the target: spread sideways and up and down, number,
    /// damage and sides of the die it is rolled with.
    MonsterBulletAttack,
    /// Explode: damage and radius.
    RadiusDamage,
    /// Let monsters hear the target.
    NoiseAlert,
    /// Chase and raise corpses, as the arch-vile: the state to enter then and
    /// the sound.
    HealChase,
    /// Go to a state if the health is below a number.
    JumpIfHealthBelow,
    /// Go to a state if the target is in sight, within a field of view.
    JumpIfTargetInSight,
    /// Go to a state if the target is nearer than a distance.
    JumpIfTargetCloser,
    /// Go to a state if all these flags are set: the original's and MBF21's.
    JumpIfFlagsSet,
    /// Set flags: the original's and MBF21's.
    AddFlags,
    /// Clear flags: the original's and MBF21's.
    RemoveFlags,
    /// Spawn a thing: its number, angle, place ahead, to the left and up, and
    /// speed the same ways.
    SpawnObject,
    /// Fire a missile at the target: its thing number, angle, pitch and start
    /// to the right and up.
    MonsterProjectile,
    /// Steer toward what the missile seeks: the angle below which it turns all
    /// the way, and the most it turns above.
    SeekTracer,
    /// Look for something to seek: field of view and distance in blocks.
    FindTracer,
    /// Seek nothing any more.
    ClearTracer,
    /// Go to a state if what it seeks is in sight, within a field of view.
    JumpIfTracerInSight,
    /// Go to a state if what it seeks is nearer than a distance.
    JumpIfTracerCloser,
    /// Fire a missile of the player's: its thing number, angle, pitch and
    /// start to the right and up.
    WeaponProjectile,
    /// Fire bullets of the player's: spread sideways and up and down, number,
    /// damage and sides of the die it is rolled with.
    WeaponBulletAttack,
    /// Hit what is in front of the player: damage, sides of the die it is
    /// rolled with, factor with berserk, sound of a hit and reach.
    WeaponMeleeAttack,
    /// Play a sound, everywhere at full volume if the second argument is not 0.
    WeaponSound,
    /// Go to a state of the weapon in a number of 256 cases.
    WeaponJump,
    /// Use ammunition: how much, or one attack's for 0.
    ConsumeAmmo,
    /// Go to a state of the weapon if there is less ammunition than a number,
    /// or than one attack needs for 0.
    CheckAmmo,
    /// Go to a state of the weapon while attack is held and there is enough
    /// ammunition, which does not count if the second argument is not 0.
    RefireTo,
    /// Show the flash from a state on.
    GunFlashTo,
    /// Let monsters hear the player.
    WeaponAlert,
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
    /// The action function of this name, in upper or lower case, as in BEX's
    /// `[CODEPTR]` blocks. `None` for one Redlink does not have.
    ///
    /// ```
    /// use redlink_definitions::actors::ActionFunction;
    ///
    /// let spray = ActionFunction::from_name("BFGSpray");
    /// assert_eq!(spray, Some(ActionFunction::BfgSpray));
    /// assert_eq!(ActionFunction::from_name("NoSuchName"), None);
    /// ```
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        let name: StringDeserializer<Error> =
            name.to_ascii_lowercase().into_deserializer();
        Self::deserialize(name).ok()
    }

    /// The standard that introduced this action function. Older ones do not
    /// have it, so patches for them cannot use it.
    ///
    /// ```
    /// use redlink_definitions::CompatibilityStandard;
    /// use redlink_definitions::actors::ActionFunction;
    ///
    /// let origin = ActionFunction::Mushroom.introduced_by();
    /// assert_eq!(origin, CompatibilityStandard::Mbf);
    /// ```
    #[must_use]
    pub const fn introduced_by(self) -> CompatibilityStandard {
        // Without a wildcard, so that a new one cannot be forgotten.
        match self {
            Self::Look
            | Self::Chase
            | Self::FaceTarget
            | Self::PosAttack
            | Self::SPosAttack
            | Self::TroopAttack
            | Self::SargAttack
            | Self::HeadAttack
            | Self::BruisAttack
            | Self::SkullAttack
            | Self::CyberAttack
            | Self::SpidRefire
            | Self::CPosAttack
            | Self::CPosRefire
            | Self::BspiAttack
            | Self::BabyMetal
            | Self::FatRaise
            | Self::FatAttack1
            | Self::FatAttack2
            | Self::FatAttack3
            | Self::PainAttack
            | Self::PainDie
            | Self::SkelWhoosh
            | Self::SkelFist
            | Self::SkelMissile
            | Self::Tracer
            | Self::KeenDie
            | Self::VileChase
            | Self::VileStart
            | Self::VileTarget
            | Self::VileAttack
            | Self::StartFire
            | Self::Fire
            | Self::FireCrackle
            | Self::BrainScream
            | Self::BrainPain
            | Self::BrainExplode
            | Self::BrainDie
            | Self::BrainAwake
            | Self::BrainSpit
            | Self::SpawnSound
            | Self::SpawnFly
            | Self::Metal
            | Self::Hoof
            | Self::Pain
            | Self::Scream
            | Self::XScream
            | Self::PlayerScream
            | Self::Fall
            | Self::BossDeath
            | Self::Explode
            | Self::WeaponReady
            | Self::Lower
            | Self::Raise
            | Self::ReFire
            | Self::Punch
            | Self::FirePistol
            | Self::FireShotgun
            | Self::FireCGun
            | Self::FireShotgun2
            | Self::CheckReload
            | Self::OpenShotgun2
            | Self::LoadShotgun2
            | Self::CloseShotgun2
            | Self::Saw
            | Self::FireMissile
            | Self::FirePlasma
            | Self::FireBfg
            | Self::BfgSound
            | Self::BfgSpray
            | Self::GunFlash
            | Self::Light0
            | Self::Light1
            | Self::Light2 => CompatibilityStandard::Vanilla,
            Self::Detonate
            | Self::Spawn
            | Self::Turn
            | Self::Face
            | Self::Scratch
            | Self::PlaySound
            | Self::RandomJump
            | Self::Die
            | Self::LineEffect
            | Self::Mushroom => CompatibilityStandard::Mbf,
            Self::MonsterMeleeAttack
            | Self::MonsterBulletAttack
            | Self::RadiusDamage
            | Self::NoiseAlert
            | Self::HealChase
            | Self::JumpIfHealthBelow
            | Self::JumpIfTargetInSight
            | Self::JumpIfTargetCloser
            | Self::JumpIfFlagsSet
            | Self::AddFlags
            | Self::RemoveFlags
            | Self::SpawnObject
            | Self::MonsterProjectile
            | Self::SeekTracer
            | Self::FindTracer
            | Self::ClearTracer
            | Self::JumpIfTracerInSight
            | Self::JumpIfTracerCloser
            | Self::WeaponProjectile
            | Self::WeaponBulletAttack
            | Self::WeaponMeleeAttack
            | Self::WeaponSound
            | Self::WeaponJump
            | Self::ConsumeAmmo
            | Self::CheckAmmo
            | Self::RefireTo
            | Self::GunFlashTo
            | Self::WeaponAlert => CompatibilityStandard::Mbf21,
        }
    }

    /// How many [arguments](crate::StateArguments) this action function takes
    /// from its state.
    ///
    /// ```
    /// use redlink_definitions::actors::ActionFunction;
    ///
    /// assert_eq!(ActionFunction::RadiusDamage.argument_count(), 2);
    /// // Those of MBF use other numbers of the state.
    /// assert_eq!(ActionFunction::Mushroom.argument_count(), 0);
    /// ```
    #[must_use]
    pub const fn argument_count(self) -> usize {
        match self {
            Self::SpawnObject => 8,
            Self::MonsterBulletAttack
            | Self::MonsterProjectile
            | Self::WeaponProjectile
            | Self::WeaponBulletAttack
            | Self::WeaponMeleeAttack => 5,
            Self::MonsterMeleeAttack => 4,
            Self::JumpIfFlagsSet => 3,
            Self::RadiusDamage
            | Self::HealChase
            | Self::JumpIfHealthBelow
            | Self::JumpIfTargetInSight
            | Self::JumpIfTargetCloser
            | Self::AddFlags
            | Self::RemoveFlags
            | Self::SeekTracer
            | Self::FindTracer
            | Self::JumpIfTracerInSight
            | Self::JumpIfTracerCloser
            | Self::WeaponSound
            | Self::WeaponJump
            | Self::CheckAmmo
            | Self::RefireTo
            | Self::GunFlashTo => 2,
            Self::ConsumeAmmo => 1,
            _ => 0,
        }
    }

    /// Whether the first argument is the number of a state to go to.
    ///
    /// ```
    /// use redlink_definitions::actors::ActionFunction;
    ///
    /// assert!(ActionFunction::JumpIfHealthBelow.names_a_state());
    /// assert!(!ActionFunction::RadiusDamage.names_a_state());
    /// ```
    #[must_use]
    pub const fn names_a_state(self) -> bool {
        matches!(
            self,
            Self::HealChase
                | Self::JumpIfHealthBelow
                | Self::JumpIfTargetInSight
                | Self::JumpIfTargetCloser
                | Self::JumpIfFlagsSet
                | Self::JumpIfTracerInSight
                | Self::JumpIfTracerCloser
                | Self::WeaponJump
                | Self::CheckAmmo
                | Self::RefireTo
                | Self::GunFlashTo
        )
    }

    /// Whether the first argument is the number of a thing to spawn.
    ///
    /// ```
    /// use redlink_definitions::actors::ActionFunction;
    ///
    /// assert!(ActionFunction::SpawnObject.names_a_thing());
    /// assert!(!ActionFunction::RadiusDamage.names_a_thing());
    /// ```
    #[must_use]
    pub const fn names_a_thing(self) -> bool {
        matches!(
            self,
            Self::SpawnObject
                | Self::MonsterProjectile
                | Self::WeaponProjectile
        )
    }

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
                | Self::MonsterBulletAttack
                | Self::WeaponBulletAttack
                | Self::WeaponMeleeAttack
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
            Self::Mushroom => Some(ActorClass::FatShot),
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
