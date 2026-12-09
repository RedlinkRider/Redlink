use crate::level::SkillLevel;
use crate::things::DoomPickupKind;

const INVULNERABILITY_TICS: u16 = 30 * 35;
const INVISIBILITY_TICS: u16 = 60 * 35;
const RADIATION_SUIT_TICS: u16 = 60 * 35;
const LIGHT_AMPLIFICATION_TICS: u16 = 120 * 35;

pub use redlink_definitions::actors::AmmoType;

/// Basic health, armor, and ammunition state gained from nonweapon pickups.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PlayerInventory {
    pub(super) health: u16,
    pub(super) armor: u16,
    pub(super) armor_class: u8,
    ammo: Ammunition,
    backpack: bool,
    pub(super) powers: PlayerPowers,
}

/// Active Doom power-up state, with timed effects measured in classic tics.
///
/// TODO: Connect invisibility and light amplification to actor and renderer
/// consumers, and connect computer-map state to automap behavior.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PlayerPowers {
    pub(super) invulnerability_tics: u16,
    invisibility_tics: u16,
    pub(super) radiation_suit_tics: u16,
    light_amplification_tics: u16,
    berserk: bool,
    computer_map: bool,
}

impl PlayerPowers {
    const fn new() -> Self {
        Self {
            invulnerability_tics: 0,
            invisibility_tics: 0,
            radiation_suit_tics: 0,
            light_amplification_tics: 0,
            berserk: false,
            computer_map: false,
        }
    }

    #[must_use]
    pub const fn invulnerability_tics(self) -> u16 {
        self.invulnerability_tics
    }

    #[must_use]
    pub const fn invisibility_tics(self) -> u16 {
        self.invisibility_tics
    }

    #[must_use]
    pub const fn radiation_suit_tics(self) -> u16 {
        self.radiation_suit_tics
    }

    #[must_use]
    pub const fn light_amplification_tics(self) -> u16 {
        self.light_amplification_tics
    }

    #[must_use]
    pub const fn berserk(self) -> bool {
        self.berserk
    }

    #[must_use]
    pub const fn computer_map(self) -> bool {
        self.computer_map
    }

    pub(super) fn advance(&mut self, elapsed_tics: u16) {
        self.invulnerability_tics =
            self.invulnerability_tics.saturating_sub(elapsed_tics);
        self.invisibility_tics =
            self.invisibility_tics.saturating_sub(elapsed_tics);
        self.radiation_suit_tics =
            self.radiation_suit_tics.saturating_sub(elapsed_tics);
        self.light_amplification_tics =
            self.light_amplification_tics.saturating_sub(elapsed_tics);
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Ammunition {
    bullets: u16,
    shells: u16,
    rockets: u16,
    cells: u16,
}

impl Ammunition {
    const fn new() -> Self {
        Self { bullets: 50, shells: 0, rockets: 0, cells: 0 }
    }

    const fn get(self, kind: AmmoType) -> u16 {
        match kind {
            AmmoType::Bullets => self.bullets,
            AmmoType::Shells => self.shells,
            AmmoType::Rockets => self.rockets,
            AmmoType::Cells => self.cells,
        }
    }

    fn get_mut(&mut self, kind: AmmoType) -> &mut u16 {
        match kind {
            AmmoType::Bullets => &mut self.bullets,
            AmmoType::Shells => &mut self.shells,
            AmmoType::Rockets => &mut self.rockets,
            AmmoType::Cells => &mut self.cells,
        }
    }
}

impl PlayerInventory {
    pub(super) const fn new() -> Self {
        Self {
            health: 100,
            armor: 0,
            armor_class: 0,
            ammo: Ammunition::new(),
            backpack: false,
            powers: PlayerPowers::new(),
        }
    }

    /// State retained when the player starts another campaign map.
    #[must_use]
    pub fn for_next_level(mut self) -> Self {
        self.powers = PlayerPowers::new();
        self
    }

    #[must_use]
    pub const fn health(self) -> u16 {
        self.health
    }

    #[must_use]
    pub const fn armor(self) -> u16 {
        self.armor
    }

    #[must_use]
    pub const fn armor_class(self) -> u8 {
        self.armor_class
    }

    #[must_use]
    pub const fn ammo(self, kind: AmmoType) -> u16 {
        self.ammo.get(kind)
    }

    /// Maximum carried ammunition, including the backpack capacity increase.
    #[must_use]
    pub const fn max_ammo(self, kind: AmmoType) -> u16 {
        let base = match kind {
            AmmoType::Bullets => 200,
            AmmoType::Shells | AmmoType::Rockets => 50,
            AmmoType::Cells => 300,
        };
        base * if self.backpack { 2 } else { 1 }
    }

    #[must_use]
    pub const fn has_backpack(self) -> bool {
        self.backpack
    }

    #[must_use]
    pub const fn powers(self) -> PlayerPowers {
        self.powers
    }

    /// Gives `pickup` to the player. A dropped clip holds half the ammo.
    pub(super) fn apply_pickup(
        &mut self,
        pickup: DoomPickupKind,
        skill: SkillLevel,
        dropped: bool,
    ) -> bool {
        let ammo_amount = |amount: u16| {
            if matches!(skill, SkillLevel::Baby | SkillLevel::Nightmare) {
                amount.saturating_mul(2)
            } else {
                amount
            }
        };
        match pickup {
            DoomPickupKind::HealthBonus => self.heal(1, 200),
            DoomPickupKind::Stimpack => self.heal(10, 100),
            DoomPickupKind::Medikit => self.heal(25, 100),
            DoomPickupKind::SoulSphere => self.heal(100, 200),
            DoomPickupKind::ArmorBonus => {
                if self.armor == 200 {
                    return false;
                }
                self.armor = (self.armor + 1).min(200);
                if self.armor_class == 0 {
                    self.armor_class = 1;
                }
                true
            }
            DoomPickupKind::GreenArmor => {
                if self.armor >= 100 {
                    return false;
                }
                self.armor = 100;
                self.armor_class = 1;
                true
            }
            DoomPickupKind::BlueArmor => {
                if self.armor >= 200 && self.armor_class == 2 {
                    return false;
                }
                self.armor = 200;
                self.armor_class = 2;
                true
            }
            DoomPickupKind::BulletClip => {
                let clip = if dropped { 5 } else { 10 };
                self.add_ammo(AmmoType::Bullets, ammo_amount(clip))
            }
            DoomPickupKind::BulletBox => {
                self.add_ammo(AmmoType::Bullets, ammo_amount(50))
            }
            DoomPickupKind::Shells => {
                self.add_ammo(AmmoType::Shells, ammo_amount(4))
            }
            DoomPickupKind::ShellBox => {
                self.add_ammo(AmmoType::Shells, ammo_amount(20))
            }
            DoomPickupKind::Rocket => {
                self.add_ammo(AmmoType::Rockets, ammo_amount(1))
            }
            DoomPickupKind::RocketBox => {
                self.add_ammo(AmmoType::Rockets, ammo_amount(5))
            }
            DoomPickupKind::EnergyCell => {
                self.add_ammo(AmmoType::Cells, ammo_amount(20))
            }
            DoomPickupKind::EnergyCellPack => {
                self.add_ammo(AmmoType::Cells, ammo_amount(100))
            }
            DoomPickupKind::Backpack => {
                let newly_acquired = !self.backpack;
                self.backpack = true;
                let mut changed = newly_acquired;
                for (kind, amount) in [
                    (AmmoType::Bullets, 10),
                    (AmmoType::Shells, 4),
                    (AmmoType::Rockets, 1),
                    (AmmoType::Cells, 20),
                ] {
                    changed |= self.add_ammo(kind, ammo_amount(amount));
                }
                changed
            }
            DoomPickupKind::Invulnerability => {
                self.powers.invulnerability_tics = INVULNERABILITY_TICS;
                true
            }
            DoomPickupKind::Berserk => {
                self.powers.berserk = true;
                self.heal(100, 100);
                true
            }
            DoomPickupKind::Invisibility => {
                self.powers.invisibility_tics = INVISIBILITY_TICS;
                true
            }
            DoomPickupKind::RadiationSuit => {
                self.powers.radiation_suit_tics = RADIATION_SUIT_TICS;
                true
            }
            DoomPickupKind::ComputerMap => {
                if self.powers.computer_map {
                    return false;
                }
                self.powers.computer_map = true;
                true
            }
            DoomPickupKind::LightAmplification => {
                self.powers.light_amplification_tics = LIGHT_AMPLIFICATION_TICS;
                true
            }
            DoomPickupKind::MegaSphere => {
                // TODO: Only expose editor number 83 in commercial mode once
                // the runtime receives the active game mode.
                self.health = 200;
                self.armor = 200;
                self.armor_class = 2;
                true
            }
        }
    }

    /// Uses `amount` of `kind`, as far as there is any.
    pub(super) fn use_ammo(&mut self, kind: AmmoType, amount: u16) {
        let ammo = self.ammo.get_mut(kind);
        *ammo = ammo.saturating_sub(amount);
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
        *ammo > previous
    }

    pub(super) fn apply_damage(&mut self, amount: u16) -> u16 {
        if amount == 0 || self.health == 0 {
            return 0;
        }
        let absorbed = match self.armor_class {
            1 => 3,
            2 => 2,
            _ => return self.apply_health_damage(amount),
        };
        let absorbed = (amount / absorbed).min(self.armor);
        self.armor -= absorbed;
        if self.armor == 0 {
            self.armor_class = 0;
        }
        self.apply_health_damage(amount - absorbed)
    }

    fn apply_health_damage(&mut self, amount: u16) -> u16 {
        let previous = self.health;
        self.health = self.health.saturating_sub(amount);
        previous - self.health
    }
}
