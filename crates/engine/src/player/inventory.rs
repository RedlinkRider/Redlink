//! What the player carries: health, armor, ammunition and weapons, and
//! the pickups that give them.

use redlink_definitions::{AmmoSource, GameDefinitions, ItemPickup};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::cheats::BeholdPower;
use crate::level::{Definitions, RuntimeLevel, SkillLevel};
use crate::things::DoomPickupKind;

use super::powers::{
    INVISIBILITY_TICS, INVULNERABILITY_TICS, LIGHT_AMPLIFICATION_TICS,
    PlayerPowers, RADIATION_SUIT_TICS,
};

pub use redlink_definitions::actors::{AmmoType, WeaponType};
use redlink_definitions::actors::{WeaponFlag, WeaponFlags};

/// Health, armor, ammunition, weapons and powers gained from pickups.
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_engine::{AmmoType, KeyLock, PlayerBody, WeaponType};
///
/// let mut player = PlayerBody::spawn(&room::level()?)?;
/// let start = player.inventory();
/// assert_eq!((start.health(), start.armor(), start.armor_class()), (100, 0, 0));
/// assert_eq!(start.ready_weapon(), WeaponType::Pistol);
/// assert_eq!(start.ready_ammo(), Some(AmmoType::Bullets));
/// assert_eq!(start.ammo(AmmoType::Bullets), 50);
/// assert_eq!(start.max_ammo(AmmoType::Bullets), 200);
/// assert!(!start.has_backpack());
///
/// // `IDKFA`, `IDCHOPPERS` and `IDDQD`.
/// player.give_all_weapons(true);
/// player.give_choppers();
/// assert!(player.toggle_god_mode());
/// let armed = player.inventory();
/// assert!(armed.owns_weapon(WeaponType::Chainsaw) && armed.god_mode());
/// assert_eq!((armed.armor(), armed.armor_class()), (200, 2));
/// assert!(player.has_keys_for(KeyLock::Any));
/// assert_eq!(player.apply_damage(50), 0);
/// // `IDCLIP`: walls no longer stop the player.
/// assert!(player.toggle_no_clipping());
///
/// // Weapons go along to the next level, powers do not.
/// let next = armed.for_next_level();
/// assert!(next.owns_weapon(WeaponType::Chainsaw));
/// assert_eq!(next.powers().invulnerability_tics(), 0);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PlayerInventory {
    pub(super) health: u16,
    pub(super) armor: u16,
    pub(super) armor_class: u8,
    ammo: Ammunition,
    backpack: bool,
    /// One bit per [`WeaponType`] the player owns. Source: `weaponowned`.
    #[serde(
        serialize_with = "save_weapons",
        deserialize_with = "load_weapons"
    )]
    weapons: u16,
    /// The weapon in hand. Source: `readyweapon`.
    ready_weapon: WeaponType,
    /// The weapon to change to once the one in hand is lowered. Source:
    /// `pendingweapon`.
    pending_weapon: Option<WeaponType>,
    /// One bit per [`WeaponType`] the game lacks, never selected.
    /// Not saved: it comes from the game the level belongs to.
    #[serde(skip)]
    missing_weapons: u16,
    /// Not saved either, for the same reason.
    #[serde(skip)]
    game: Definitions,
    /// Whether the weapons' flags decide what new ammunition changes to. Not
    /// saved: it comes from the level's rules.
    #[serde(skip)]
    changes_by_flags: bool,
    pub(super) powers: PlayerPowers,
    /// Whether damage is ignored. Source: `CF_GODMODE`.
    pub(super) god_mode: bool,
    /// Whether the player passes through walls and things. Source:
    /// `CF_NOCLIP`.
    pub(super) no_clipping: bool,
}

const fn weapon_bit(weapon: WeaponType) -> u16 {
    1 << weapon as u16
}

fn weapon_bits(weapons: impl IntoIterator<Item = WeaponType>) -> u16 {
    weapons.into_iter().fold(0, |bits, weapon| bits | weapon_bit(weapon))
}

/// Saves weapon bits as the names of the weapons.
fn save_weapons<S: Serializer>(
    bits: &u16,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(
        WeaponType::ALL
            .iter()
            .filter(|&&weapon| bits & weapon_bit(weapon) != 0),
    )
}

fn load_weapons<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<u16, D::Error> {
    Ok(weapon_bits(Vec::deserialize(deserializer)?))
}

/// Sets a power's timer to its full `tics`.
const fn start_power(timer: &mut u16, tics: u16) -> bool {
    *timer = tics;
    true
}

/// How the player came by ammunition.
#[derive(Clone, Copy)]
struct Found {
    source: AmmoSource,
    skill: SkillLevel,
    dropped: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
struct Ammunition {
    bullets: u16,
    shells: u16,
    rockets: u16,
    cells: u16,
    /// Not in saved games from before ID24's weapons.
    #[serde(default, skip_serializing_if = "is_zero")]
    fuel: u16,
}

fn is_zero(amount: &u16) -> bool {
    *amount == 0
}

impl Ammunition {
    /// What the player starts `game` with.
    fn new(game: &GameDefinitions) -> Self {
        let initial = |kind| game.ammo(kind).initial;
        Self {
            bullets: initial(AmmoType::Bullets),
            shells: initial(AmmoType::Shells),
            rockets: initial(AmmoType::Rockets),
            cells: initial(AmmoType::Cells),
            fuel: initial(AmmoType::Fuel),
        }
    }

    const fn get(self, kind: AmmoType) -> u16 {
        match kind {
            AmmoType::Bullets => self.bullets,
            AmmoType::Shells => self.shells,
            AmmoType::Rockets => self.rockets,
            AmmoType::Cells => self.cells,
            AmmoType::Fuel => self.fuel,
        }
    }

    fn get_mut(&mut self, kind: AmmoType) -> &mut u16 {
        match kind {
            AmmoType::Bullets => &mut self.bullets,
            AmmoType::Shells => &mut self.shells,
            AmmoType::Rockets => &mut self.rockets,
            AmmoType::Cells => &mut self.cells,
            AmmoType::Fuel => &mut self.fuel,
        }
    }
}

impl PlayerInventory {
    pub(super) fn new(game: &'static GameDefinitions) -> Self {
        let misc = game.misc();
        Self {
            health: misc.initial_health,
            armor: 0,
            armor_class: 0,
            ammo: Ammunition::new(game),
            backpack: false,
            weapons: weapon_bit(WeaponType::Fist)
                | weapon_bit(WeaponType::Pistol),
            ready_weapon: WeaponType::Pistol,
            pending_weapon: None,
            missing_weapons: 0,
            game: Definitions(game),
            changes_by_flags: false,
            powers: PlayerPowers::new(),
            god_mode: false,
            no_clipping: false,
        }
    }

    /// What the player takes to the next level. One who left dead starts again
    /// from nothing, and a weapon change under way is dropped. Source:
    /// `G_PlayerFinishLevel`, `PST_REBORN`, `P_SetupPsprites`.
    /// See the [example](Self).
    #[must_use]
    pub fn for_next_level(self) -> Self {
        if self.health == 0 {
            return self.for_new_game();
        }
        Self { powers: PlayerPowers::new(), pending_weapon: None, ..self }
    }

    /// What the player starts a new game of the same definitions with.
    pub(super) fn for_new_game(self) -> Self {
        Self::new(self.game.0)
    }

    /// Whether the god mode cheat is on. See the [example](Self).
    #[must_use]
    pub const fn god_mode(self) -> bool {
        self.god_mode
    }

    #[must_use]
    /// Current player health. See the [example](Self).
    pub const fn health(self) -> u16 {
        self.health
    }

    #[must_use]
    /// Current armor points. See the [example](Self).
    pub const fn armor(self) -> u16 {
        self.armor
    }

    #[must_use]
    /// Armor type, or zero when unarmored. See the [example](Self).
    pub const fn armor_class(self) -> u8 {
        self.armor_class
    }

    #[must_use]
    /// Ammunition held for this ammo type. See the [example](Self).
    pub const fn ammo(self, kind: AmmoType) -> u16 {
        self.ammo.get(kind)
    }

    /// Whether the player owns `weapon`. See the [example](Self).
    #[must_use]
    pub const fn owns_weapon(self, weapon: WeaponType) -> bool {
        self.weapons & weapon_bit(weapon) != 0
    }

    /// The weapon in hand. See the [example](Self).
    #[must_use]
    pub const fn ready_weapon(self) -> WeaponType {
        self.ready_weapon
    }

    /// The weapon to change to once the one in hand is lowered.
    /// See the [example](crate::PlayerBody).
    #[must_use]
    pub const fn pending_weapon(self) -> Option<WeaponType> {
        self.pending_weapon
    }

    /// Whether the player owns `weapon` and the game has it.
    const fn can_select(self, weapon: WeaponType) -> bool {
        self.owns_weapon(weapon)
            && self.missing_weapons & weapon_bit(weapon) == 0
    }

    /// Sets the weapons the game lacks, which are never selected.
    pub(super) fn set_missing_weapons(&mut self, weapons: &[WeaponType]) {
        self.missing_weapons = weapon_bits(weapons.iter().copied());
    }

    /// Goes on with the ammunition and weapons of `game`.
    pub(super) const fn set_definitions(
        &mut self,
        game: &'static GameDefinitions,
    ) {
        self.game = Definitions(game);
    }

    /// Goes on with the ammunition, weapons and rules of `level`.
    pub(super) fn follow_rules_of(&mut self, level: &RuntimeLevel) {
        self.set_definitions(level.definitions());
        self.set_missing_weapons(level.missing_weapons());
        self.changes_by_flags = level.profile().ammo_changes_weapons_by_flags();
    }

    /// The ammunition the weapon in hand uses; `None` if it uses none.
    /// See the [example](Self).
    #[must_use]
    pub fn ready_ammo(self) -> Option<AmmoType> {
        self.game.0.weapon(self.ready_weapon).ammo_type
    }

    /// The flags of the weapon in hand.
    pub(crate) fn weapon_flags(self) -> WeaponFlags {
        self.game.0.weapon(self.ready_weapon).flags
    }

    /// Whether the weapon in hand has `flag`.
    pub(super) fn weapon_has(self, flag: WeaponFlag) -> bool {
        self.weapon_flags().has(flag)
    }

    /// The `IDFA` cheat, or with `keys` the `IDKFA` cheat: every weapon, full
    /// ammunition and blue armor. Source: `cheat_ammonokey` and `cheat_ammo`
    /// in `ST_Responder`.
    pub(super) fn give_all_weapons(&mut self, keys: bool) {
        let game = self.game.0;
        self.weapons = weapon_bits(game.weapon_types());
        for kind in game.ammo_types() {
            *self.ammo.get_mut(kind) = self.max_ammo(kind);
        }
        let misc = self.game.0.misc();
        (self.armor, self.armor_class) = if keys {
            (misc.idkfa_armor, misc.idkfa_armor_class)
        } else {
            (misc.idfa_armor, misc.idfa_armor_class)
        };
    }

    /// Sets the health god mode starts with. Source: `cheat_god` in
    /// `ST_Responder`.
    pub(super) const fn restore_god_health(&mut self) {
        self.health = self.game.0.misc().god_mode_health;
    }

    /// The `IDBEHOLD` cheat for `power`: given as its pickup gives it,
    /// without the berserk's change to the fist, or when held, left a tic
    /// to run out. Berserk is taken away at once and the computer map stays.
    /// Source: `cheat_powerup`, `P_GivePower`.
    pub(super) fn toggle_power(&mut self, power: BeholdPower) {
        let powers = &mut self.powers;
        let timed = match power {
            BeholdPower::Invulnerability => {
                Some((&mut powers.invulnerability_tics, INVULNERABILITY_TICS))
            }
            BeholdPower::Invisibility => {
                Some((&mut powers.invisibility_tics, INVISIBILITY_TICS))
            }
            BeholdPower::RadiationSuit => {
                Some((&mut powers.radiation_suit_tics, RADIATION_SUIT_TICS))
            }
            BeholdPower::LightAmplification => Some((
                &mut powers.light_amplification_tics,
                LIGHT_AMPLIFICATION_TICS,
            )),
            BeholdPower::Strength | BeholdPower::ComputerMap => None,
        };
        if let Some((tics, full)) = timed {
            *tics = if *tics == 0 { full } else { 1 };
            return;
        }
        if power == BeholdPower::ComputerMap {
            powers.computer_map = true;
        } else if powers.berserk_tics == 0 {
            powers.berserk_tics = 1;
            self.heal(100, 100);
        } else {
            powers.berserk_tics = 0;
        }
    }

    /// The `IDCHOPPERS` cheat: the chainsaw, and invulnerability set to
    /// true, which as a tic count lasts one tic. Source: `cheat_choppers`.
    pub(super) fn give_choppers(&mut self) {
        self.weapons |= weapon_bit(WeaponType::Chainsaw);
        self.powers.invulnerability_tics = 1;
    }

    /// Classic weapon change from the number keys in `P_PlayerThink`: slot
    /// 1 picks the chainsaw over the fist unless it is in hand with
    /// berserk, and slot 3 the super shotgun over the shotgun unless it is
    /// in hand.
    pub(super) fn select_slot(&mut self, slot: u8) {
        self.select_slot_with_fists(slot, false);
    }

    pub(super) fn select_slot_with_fists(
        &mut self,
        slot: u8,
        always_allow_fists: bool,
    ) {
        let number = match slot {
            1..=7 => u32::from(slot) - 1,
            // The two of ID24.
            8 => 0x9000_0000,
            9 => 0x9000_0001,
            _ => return,
        };
        let Some(weapon) = WeaponType::numbered(number) else { return };
        let weapon = match weapon {
            WeaponType::Fist
                if self.can_select(WeaponType::Chainsaw)
                    && !(self.ready_weapon == WeaponType::Chainsaw
                        && (self.powers.berserk() || always_allow_fists)) =>
            {
                WeaponType::Chainsaw
            }
            WeaponType::Shotgun
                if self.can_select(WeaponType::SuperShotgun)
                    && self.ready_weapon != WeaponType::SuperShotgun =>
            {
                WeaponType::SuperShotgun
            }
            weapon => weapon,
        };
        if self.can_select(weapon) && weapon != self.ready_weapon {
            self.change_weapon(weapon);
        }
    }

    /// Readies the pending weapon, or keeps the one in hand, and returns
    /// it. Source: `P_BringUpWeapon`.
    pub(super) fn bring_up_weapon(&mut self) -> WeaponType {
        if let Some(weapon) = self.pending_weapon.take() {
            self.ready_weapon = weapon;
        }
        self.ready_weapon
    }

    /// The weapon classic `P_CheckAmmo` changes to when the one in hand is
    /// out of ammo, best first. The original asks for these kinds of
    /// ammunition, whatever a patch lets the weapons use, unless it also says
    /// how much they use per shot.
    pub(super) fn change_for_ammo(&mut self) {
        let choice = [
            (WeaponType::PlasmaRifle, Some(AmmoType::Cells), 1),
            (WeaponType::SuperShotgun, Some(AmmoType::Shells), 3),
            (WeaponType::Chaingun, Some(AmmoType::Bullets), 1),
            (WeaponType::Shotgun, Some(AmmoType::Shells), 1),
            (WeaponType::Pistol, Some(AmmoType::Bullets), 1),
            (WeaponType::Chainsaw, None, 0),
            (WeaponType::RocketLauncher, Some(AmmoType::Rockets), 1),
            (WeaponType::Incinerator, Some(AmmoType::Fuel), 1),
            (WeaponType::Bfg9000, Some(AmmoType::Cells), 41),
            (WeaponType::CalamityBlade, Some(AmmoType::Fuel), 10),
            (WeaponType::Fist, None, 0),
        ]
        .into_iter()
        .find(|&(weapon, kind, needed)| {
            let own = self.game.0.weapon(weapon);
            let (kind, needed) = own
                .ammo_per_shot
                .map_or((kind, needed), |needed| (own.ammo_type, needed));
            self.can_select(weapon)
                && kind.is_none_or(|kind| self.ammo(kind) >= needed)
        });
        if let Some((weapon, ..)) = choice {
            self.pending_weapon = Some(weapon);
        }
    }

    /// Sets `weapon` to change to.
    const fn change_weapon(&mut self, weapon: WeaponType) {
        self.pending_weapon = Some(weapon);
    }

    /// Classic `P_GiveAmmo` changing weapons when the player had none of
    /// `kind`: to a weapon that uses it over the fist or the pistol.
    fn change_for_new_ammo(&mut self, kind: AmmoType) {
        let ready = self.ready_weapon;
        let weak = matches!(ready, WeaponType::Fist | WeaponType::Pistol);
        let weapon = match kind {
            AmmoType::Bullets if ready == WeaponType::Fist => {
                if self.can_select(WeaponType::Chaingun) {
                    WeaponType::Chaingun
                } else {
                    WeaponType::Pistol
                }
            }
            AmmoType::Shells if weak => WeaponType::Shotgun,
            AmmoType::Cells if weak => WeaponType::PlasmaRifle,
            AmmoType::Rockets if ready == WeaponType::Fist => {
                WeaponType::RocketLauncher
            }
            _ => return,
        };
        if self.can_select(weapon) {
            self.change_weapon(weapon);
        }
    }

    /// Changes weapons for ammunition of `kind`, of which the player had
    /// `previous`: from one that may be changed to the last by number that
    /// lacked ammunition and now has enough. Source: the MBF21 specification.
    fn change_by_flags(&mut self, kind: AmmoType, previous: u16) {
        let game = self.game.0;
        let ready = game.weapon(self.ready_weapon);
        if !ready.flags.has(WeaponFlag::AutoSwitchFrom)
            || ready.ammo_type == Some(kind)
        {
            return;
        }
        let now = self.ammo(kind);
        let fires_again = |&weapon: &WeaponType| {
            let new = game.weapon(weapon);
            let needed = new.ammo_needed();
            self.can_select(weapon)
                && !new.flags.has(WeaponFlag::NoAutoSwitchTo)
                && new.ammo_type == Some(kind)
                && previous < needed
                && needed <= now
        };
        if let Some(weapon) =
            WeaponType::ALL.into_iter().rev().find(fires_again)
        {
            self.change_weapon(weapon);
        }
    }

    /// Maximum carried ammunition, including the backpack capacity increase.
    /// See the [example](Self).
    #[must_use]
    pub fn max_ammo(self, kind: AmmoType) -> u16 {
        let ammo = self.game.0.ammo(kind);
        if self.backpack { ammo.max_with_backpack() } else { ammo.max }
    }

    #[must_use]
    /// Whether the player owns a backpack. See the [example](Self).
    pub const fn has_backpack(self) -> bool {
        self.backpack
    }

    pub(crate) const fn no_clipping(self) -> bool {
        self.no_clipping
    }

    #[must_use]
    /// Current timed and persistent powers. See the [example](Self).
    pub const fn powers(self) -> PlayerPowers {
        self.powers
    }

    /// Gives `pickup` to the player. A dropped clip holds half the ammo, and
    /// a dropped weapon one clip instead of two.
    pub(super) fn apply_pickup(
        &mut self,
        pickup: DoomPickupKind,
        skill: SkillLevel,
        dropped: bool,
    ) -> bool {
        let game = self.game.0;
        let misc = game.misc();
        let found = |source| Found { source, skill, dropped };
        match pickup {
            DoomPickupKind::HealthBonus => self.add_health(1, misc.max_health),
            DoomPickupKind::Stimpack => self.heal(10, 100),
            DoomPickupKind::Medikit => self.heal(25, 100),
            DoomPickupKind::SoulSphere => {
                self.add_health(misc.soulsphere_health, misc.max_soulsphere)
            }
            DoomPickupKind::ArmorBonus => self.add_armor_bonus(misc.max_armor),
            DoomPickupKind::GreenArmor => {
                self.give_armor(misc.green_armor_class)
            }
            DoomPickupKind::BlueArmor => self.give_armor(misc.blue_armor_class),
            DoomPickupKind::BulletClip => {
                self.find_ammo(AmmoType::Bullets, found(AmmoSource::Clip))
            }
            DoomPickupKind::BulletBox => {
                self.find_ammo(AmmoType::Bullets, found(AmmoSource::Box))
            }
            DoomPickupKind::Shells => {
                self.find_ammo(AmmoType::Shells, found(AmmoSource::Clip))
            }
            DoomPickupKind::ShellBox => {
                self.find_ammo(AmmoType::Shells, found(AmmoSource::Box))
            }
            DoomPickupKind::Rocket => {
                self.find_ammo(AmmoType::Rockets, found(AmmoSource::Clip))
            }
            DoomPickupKind::RocketBox => {
                self.find_ammo(AmmoType::Rockets, found(AmmoSource::Box))
            }
            DoomPickupKind::EnergyCell => {
                self.find_ammo(AmmoType::Cells, found(AmmoSource::Clip))
            }
            DoomPickupKind::EnergyCellPack => {
                self.find_ammo(AmmoType::Cells, found(AmmoSource::Box))
            }
            DoomPickupKind::Backpack => {
                self.take_backpack(found(AmmoSource::Backpack))
            }
            DoomPickupKind::Invulnerability => start_power(
                &mut self.powers.invulnerability_tics,
                INVULNERABILITY_TICS,
            ),
            DoomPickupKind::Berserk => self.take_berserk(),
            DoomPickupKind::Invisibility => start_power(
                &mut self.powers.invisibility_tics,
                INVISIBILITY_TICS,
            ),
            DoomPickupKind::RadiationSuit => start_power(
                &mut self.powers.radiation_suit_tics,
                RADIATION_SUIT_TICS,
            ),
            DoomPickupKind::ComputerMap => {
                !std::mem::replace(&mut self.powers.computer_map, true)
            }
            DoomPickupKind::LightAmplification => start_power(
                &mut self.powers.light_amplification_tics,
                LIGHT_AMPLIFICATION_TICS,
            ),
            DoomPickupKind::MegaSphere => {
                // TODO: Only expose editor number 83 in commercial mode once
                // the runtime receives the active game mode.
                self.health = misc.megasphere_health;
                // Always the second class, whatever that of blue armor.
                self.give_armor(2);
                true
            }
            DoomPickupKind::Weapon(weapon) => {
                self.take_weapon(weapon, found(AmmoSource::Weapon))
            }
        }
    }

    /// Gives as much of `kind` as `category` says, in the bits of ID24's
    /// `Pickup ammo category`.
    pub(super) fn take_ammo(
        &mut self,
        kind: AmmoType,
        category: u32,
        skill: SkillLevel,
        dropped: bool,
    ) -> bool {
        const DEATHMATCH: u32 = 0x8;
        let source = match category & 0x3 {
            1 => AmmoSource::Box,
            2 if category & DEATHMATCH != 0 => AmmoSource::DeathmatchWeapon,
            2 => AmmoSource::Weapon,
            3 => AmmoSource::Backpack,
            _ => AmmoSource::Clip,
        };
        let dropped = dropped || category & ItemPickup::DROPPED != 0;
        let ammo = self.game.0.ammo(kind);
        let amount = ammo.amount(source, dropped);
        self.add_ammo(kind, ammo.for_skill(amount, skill.number()))
    }

    /// Gives the ammunition of `kind` that an item of the original holds.
    fn find_ammo(&mut self, kind: AmmoType, found: Found) -> bool {
        let ammo = self.game.0.ammo(kind);
        // In the original a dropped box or backpack holds as much as another.
        let less = match found.source {
            AmmoSource::Box => ammo.dropped_box.is_some(),
            AmmoSource::Backpack => ammo.dropped_backpack.is_some(),
            _ => true,
        };
        let amount = ammo.amount(found.source, found.dropped && less);
        self.add_ammo(kind, ammo.for_skill(amount, found.skill.number()))
    }

    /// Adds `amount` of health, up to `maximum`. Taken even without need, as
    /// in `P_TouchSpecialThing`.
    fn add_health(&mut self, amount: u16, maximum: u16) -> bool {
        self.health = self.health.saturating_add(amount).min(maximum);
        true
    }

    /// Adds one point of armor, up to `maximum`, and makes it count as green
    /// armor if the player wore none. Taken even without need, too.
    fn add_armor_bonus(&mut self, maximum: u16) -> bool {
        self.armor = self.armor.saturating_add(1).min(maximum);
        if self.armor_class == 0 {
            self.armor_class = 1;
        }
        true
    }

    /// Puts on armor of 100 points per `class`, unless the player has as many
    /// already. Source: `P_GiveArmor`.
    fn give_armor(&mut self, class: u8) -> bool {
        let points = u16::from(class) * 100;
        if self.armor >= points {
            return false;
        }
        self.armor = points;
        self.armor_class = class;
        true
    }

    /// Gives the backpack and what it holds of every kind of ammunition.
    fn take_backpack(&mut self, found: Found) -> bool {
        let mut changed = !self.backpack;
        self.backpack = true;
        for kind in self.game.0.ammo_types() {
            changed |= self.find_ammo(kind, found);
        }
        changed
    }

    /// Gives berserk, full health and the fist in hand.
    fn take_berserk(&mut self) -> bool {
        self.powers.berserk_tics = 1;
        self.heal(100, 100);
        if self.ready_weapon != WeaponType::Fist {
            self.change_weapon(WeaponType::Fist);
        }
        true
    }

    /// Gives `weapon` with its ammunition, and changes to it if it is new.
    fn take_weapon(&mut self, weapon: WeaponType, found: Found) -> bool {
        let used = self.game.0.weapon(weapon).ammo_type;
        let gave_ammo = used.is_some_and(|kind| self.find_ammo(kind, found));
        let gave_weapon = !self.owns_weapon(weapon);
        self.weapons |= weapon_bit(weapon);
        if gave_weapon {
            self.change_weapon(weapon);
        }
        gave_ammo || gave_weapon
    }

    /// Uses `amount` of `kind`, as far as there is any.
    pub(super) fn use_ammo(&mut self, kind: AmmoType, amount: u16) {
        let ammo = self.ammo.get_mut(kind);
        *ammo = ammo.saturating_sub(amount);
    }

    /// Sets how much of `kind` there is, whatever the player can carry.
    pub(super) fn set_ammo(&mut self, kind: AmmoType, amount: u16) {
        *self.ammo.get_mut(kind) = amount;
    }

    fn heal(&mut self, amount: u16, maximum: u16) -> bool {
        if self.health >= maximum {
            return false;
        }
        self.health = self.health.saturating_add(amount).min(maximum);
        true
    }

    fn add_ammo(&mut self, kind: AmmoType, amount: u16) -> bool {
        let maximum = self.max_ammo(kind);
        let ammo = self.ammo.get_mut(kind);
        let previous = *ammo;
        *ammo = previous.saturating_add(amount).min(maximum);
        let gained = *ammo > previous;
        if gained && self.changes_by_flags {
            self.change_by_flags(kind, previous);
        } else if gained && previous == 0 {
            self.change_for_new_ammo(kind);
        }
        gained
    }

    /// Takes `amount` after armour absorbs its share. Returns the health
    /// lost and the damage that got past the armour.
    pub(super) fn apply_damage(&mut self, amount: u16) -> (u16, u16) {
        if amount == 0 || self.health == 0 {
            return (0, 0);
        }
        // Every class above the first counts as the second.
        let absorbed = match self.armor_class {
            0 => return (self.apply_health_damage(amount), amount),
            1 => 3,
            _ => 2,
        };
        let absorbed = (amount / absorbed).min(self.armor);
        self.armor -= absorbed;
        if self.armor == 0 {
            self.armor_class = 0;
        }
        let taken = amount - absorbed;
        (self.apply_health_damage(taken), taken)
    }

    fn apply_health_damage(&mut self, amount: u16) -> u16 {
        let previous = self.health;
        self.health = self.health.saturating_sub(amount);
        previous - self.health
    }
}
