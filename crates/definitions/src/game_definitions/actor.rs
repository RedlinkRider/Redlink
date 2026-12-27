//! The properties of one actor class.

use super::FirstStates;
use crate::actors::{ActorClass, ActorFlags, AmmoType};

/// The number of a sound effect, as in DeHackEd; 0 is none. See the
/// [example](ActorDefinition).
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct SoundId(pub u32);

impl SoundId {
    const SIGHT_VARIANTS: [&'static [Self]; 2] =
        [&[Self(36), Self(37), Self(38)], &[Self(39), Self(40)]];
    const DEATH_VARIANTS: [&'static [Self]; 2] =
        [&[Self(59), Self(60), Self(61)], &[Self(62), Self(63)]];

    /// The sounds one of which is picked at random when a monster with this
    /// sight sound notices the player; empty when it always plays its own.
    /// Source: `A_Look`.
    ///
    /// ```
    /// use redlink_definitions::GameDefinitions;
    /// use redlink_definitions::actors::ActorClass;
    ///
    /// let game = GameDefinitions::builtin();
    /// let imp = game.actor(ActorClass::DoomImp).sounds;
    /// assert_eq!(imp.see.sight_variants().len(), 2);
    /// assert_eq!(imp.death.death_variants().len(), 2);
    /// let demon = game.actor(ActorClass::Demon).sounds;
    /// assert!(demon.see.sight_variants().is_empty());
    /// ```
    #[must_use]
    pub fn sight_variants(self) -> &'static [Self] {
        Self::group_of(self, Self::SIGHT_VARIANTS)
    }

    /// As [`Self::sight_variants`], for the sound of dying. Source:
    /// `A_Scream`.
    #[must_use]
    pub fn death_variants(self) -> &'static [Self] {
        Self::group_of(self, Self::DEATH_VARIANTS)
    }

    fn group_of(self, groups: [&'static [Self]; 2]) -> &'static [Self] {
        groups
            .into_iter()
            .find(|group| group.contains(&self))
            .unwrap_or_default()
    }
}

/// The sounds of an actor. Source: the sounds of `mobjinfo_t`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ActorSounds {
    /// Played on noticing the player, or on firing a missile.
    pub see: SoundId,
    /// Played on starting a melee attack.
    pub attack: SoundId,
    /// Played in pain.
    pub pain: SoundId,
    /// Played on dying, or on a missile's impact.
    pub death: SoundId,
    /// Played now and then while chasing.
    pub active: SoundId,
}

/// The properties of one actor class. Source: `mobjinfo_t`.
///
/// ```
/// use redlink_definitions::actors::ActorClass;
/// use redlink_definitions::GameDefinitions;
///
/// let game = GameDefinitions::builtin();
/// let demon = game.actor(ActorClass::Demon);
/// assert_eq!((demon.editor_number, demon.health), (Some(3002), 150));
/// assert_eq!((demon.radius, demon.walking_speed()), (30.0, 10.0));
/// assert_eq!(game.sound_lump(demon.sounds.see), Some("DSSGTSIT"));
///
/// // Missiles count their speed in fractions of a map unit.
/// let rocket = game.actor(ActorClass::Rocket);
/// assert_eq!(rocket.missile_speed(false), 20.0);
/// let ball = game.actor(ActorClass::BaronBall);
/// assert_eq!(ball.missile_speed(false), 15.0);
/// assert_eq!(ball.missile_speed(true), 20.0);
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActorDefinition {
    /// Class that owns these properties.
    pub class: ActorClass,
    /// Editor number of the map things that spawn it; `None` for actors
    /// spawned only at runtime.
    pub editor_number: Option<u16>,
    /// Hit points at spawn.
    pub health: i32,
    /// Map units.
    pub radius: f64,
    /// Map units.
    pub height: f64,
    /// Map units per chase step for monsters, 65,536ths of a map unit per
    /// tic for missiles. See [`Self::walking_speed`] and
    /// [`Self::missile_speed`].
    pub speed: i32,
    /// The speed with fast monsters, as on Nightmare, if it differs.
    /// DECORATE: `FastSpeed`.
    pub fast_speed: Option<i32>,
    /// Mass used to compute thrust from damage.
    pub mass: i32,
    /// Missile impact damage multiplier.
    pub damage: i32,
    /// Chance out of 256 that damage sends it to its Pain state.
    pub pain_chance: i32,
    /// Tics before a woken monster may attack.
    pub reaction_time: i32,
    /// Highest chance out of 256 of not firing a missile attack, however far
    /// the target is. DECORATE: `MinMissileChance`.
    pub min_missile_chance: i32,
    /// Distance within which a monster with a melee attack holds its
    /// missile attack; 0 for none. DECORATE: `MeleeThreshold`.
    pub melee_threshold: i32,
    /// Distance beyond which a monster holds its missile attack; 0 for
    /// none. DECORATE: `MaxTargetRange`.
    pub max_target_range: i32,
    /// Collision, movement and targeting behavior.
    pub flags: ActorFlags,
    /// [Number](super::GameDefinitions::thing) of the thing it leaves where
    /// it dies.
    pub drop_item: Option<u16>,
    /// Where each thing it can do starts in the states.
    pub states: FirstStates,
    /// The sounds it makes.
    pub sounds: ActorSounds,
}

impl ActorDefinition {
    /// A class without properties, states or sounds.
    pub(super) fn empty(class: ActorClass) -> Self {
        Self {
            class,
            editor_number: None,
            health: 0,
            radius: 0.0,
            height: 0.0,
            speed: 0,
            fast_speed: None,
            mass: 0,
            damage: 0,
            pain_chance: 0,
            reaction_time: 0,
            min_missile_chance: 200,
            melee_threshold: 0,
            max_target_range: 0,
            flags: ActorFlags::default(),
            drop_item: None,
            states: FirstStates::default(),
            sounds: ActorSounds::default(),
        }
    }

    /// The height of the feet of a map thing placed `offset` above its floor,
    /// or below its ceiling if it hangs. Source: `P_SpawnMapThing`.
    ///
    /// ```
    /// use redlink_definitions::GameDefinitions;
    ///
    /// let game = GameDefinitions::builtin();
    /// let torch = game.map_thing(44).ok_or("no torch")?;
    /// assert_eq!(torch.feet_z(8.0, 128.0, 0.0), 8.0);
    /// // A hanging victim, 88 units tall.
    /// let victim = game.map_thing(73).ok_or("no victim")?;
    /// assert_eq!(victim.feet_z(8.0, 128.0, 0.0), 40.0);
    /// # Ok::<(), &'static str>(())
    /// ```
    #[must_use]
    pub fn feet_z(&self, floor: f64, ceiling: f64, offset: f64) -> f64 {
        if self.flags.spawn_ceiling {
            ceiling - self.height - offset
        } else {
            floor + offset
        }
    }

    /// Map units per chase step. See the [example](Self).
    #[must_use]
    pub fn walking_speed(&self) -> f64 {
        f64::from(self.speed)
    }

    /// Map units per tic as a missile, with or without fast monsters.
    /// See the [example](Self).
    #[must_use]
    pub fn missile_speed(&self, fast: bool) -> f64 {
        let speed = self.fast_speed.filter(|_| fast).unwrap_or(self.speed);
        f64::from(speed) / 65_536.0
    }
}

/// Numbers of the original that belong to no table, as in DeHackEd's `Misc`
/// block. The defaults are the original's, from `G_PlayerReborn`,
/// `P_TouchSpecialThing` and `ST_Responder`. See the
/// [example](super::GameDefinitions::replace_misc).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MiscDefinition {
    /// Health at the start of a game.
    pub initial_health: u16,
    /// Bullets at the start of a game.
    pub initial_bullets: u16,
    /// The most health that health bonuses add up to.
    pub max_health: u16,
    /// The most armor that armor bonuses add up to.
    pub max_armor: u16,
    /// The class of green armor, which has 100 points per class.
    pub green_armor_class: u8,
    /// The class of blue armor.
    pub blue_armor_class: u8,
    /// The most health that soul spheres add up to.
    pub max_soulsphere: u16,
    /// Health a soul sphere adds.
    pub soulsphere_health: u16,
    /// Health with a mega sphere.
    pub megasphere_health: u16,
    /// Health when god mode turns on.
    pub god_mode_health: u16,
    /// Armor from the `IDFA` cheat.
    pub idfa_armor: u16,
    /// The class of that armor.
    pub idfa_armor_class: u8,
    /// Armor from the `IDKFA` cheat.
    pub idkfa_armor: u16,
    /// The class of that armor.
    pub idkfa_armor_class: u8,
    /// Whether missiles hurt monsters of the shooter's own species.
    pub monsters_infight: bool,
}

impl Default for MiscDefinition {
    fn default() -> Self {
        Self {
            initial_health: 100,
            initial_bullets: 50,
            max_health: 200,
            max_armor: 200,
            green_armor_class: 1,
            blue_armor_class: 2,
            max_soulsphere: 200,
            soulsphere_health: 100,
            megasphere_health: 200,
            god_mode_health: 100,
            idfa_armor: 200,
            idfa_armor_class: 2,
            idkfa_armor: 200,
            idkfa_armor_class: 2,
            monsters_infight: false,
        }
    }
}

/// How much of a kind of ammunition there is to carry and to find. Source:
/// `maxammo` and `clipammo`. See the
/// [example](super::GameDefinitions::replace_ammo).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct AmmoDefinition {
    /// The most the player can carry; a backpack doubles it.
    pub max: u16,
    /// What a clip or its like gives. Boxes and weapons give several.
    pub per_clip: u16,
}

/// The ammunition a weapon uses and where its states start. Source:
/// `weaponinfo_t`. See the [example](super::GameDefinitions::weapon).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct WeaponDefinition {
    /// `None` for weapons that use no ammunition.
    pub ammo_type: Option<AmmoType>,
    /// Ammunition used per attack.
    pub ammo_use: u16,
    /// Where each thing it can do starts in the states.
    pub states: super::WeaponFirstStates,
}
