//! The player's weapon and its muzzle flash, stepped once per world tic.

use redlink_definitions::actors::{
    ActionFunction, ActorClass, ActorDefinition, StateLabel,
};

use super::inventory::PlayerInventory;
use crate::level::{ActorState, StateTic};

/// Weapon height below the view's top edge when fully raised. Source:
/// `WEAPONTOP`.
pub const WEAPON_TOP: f64 = 32.0;
/// Weapon height when fully lowered, out of view. Source: `WEAPONBOTTOM`.
pub const WEAPON_BOTTOM: f64 = 128.0;
/// Height a weapon rises or lowers per tic. Source: `RAISESPEED`,
/// `LOWERSPEED`.
const RAISE_SPEED: f64 = 6.0;

/// An attack the weapon fired this tic, for the world to resolve.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WeaponAttack {
    /// One pistol bullet; `accurate` for the first shot of a burst.
    Pistol { accurate: bool },
}

/// The weapon in the player's view: its state, its flash and how far it is
/// raised. Source: the weapon and flash `pspdef_t`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerWeapon {
    weapon: ActorState,
    flash: Option<ActorState>,
    /// Height below the view's top edge, from [`WEAPON_TOP`] raised to
    /// [`WEAPON_BOTTOM`] lowered.
    offset_y: f64,
    /// Shots fired in a row by holding attack. Source: `refire`.
    refire: u8,
    /// Light added to the view while the flash shows. Source: `extralight`.
    extra_light: u8,
    /// Set when the weapon starts an attack, for the world's noise alert.
    noise: bool,
}

impl PlayerWeapon {
    /// The pistol, starting lowered and raising.
    pub(super) fn pistol() -> Option<Self> {
        let weapon = ActorState::enter(
            ActorClass::Pistol.definition(),
            StateLabel::Select,
            0,
        )?;
        Some(Self {
            weapon,
            flash: None,
            offset_y: WEAPON_BOTTOM,
            refire: 0,
            extra_light: 0,
            noise: false,
        })
    }

    /// The weapon's current state.
    #[must_use]
    pub const fn state(&self) -> ActorState {
        self.weapon
    }

    /// The muzzle flash's current state, while it shows.
    #[must_use]
    pub const fn flash(&self) -> Option<ActorState> {
        self.flash
    }

    /// Height below the view's top edge; see [`WEAPON_TOP`].
    #[must_use]
    pub const fn offset_y(&self) -> f64 {
        self.offset_y
    }

    /// Light added to the view by the muzzle flash.
    #[must_use]
    pub const fn extra_light(&self) -> u8 {
        self.extra_light
    }

    /// Classic `P_MovePsprites`: counts down the weapon and flash states and
    /// runs the action functions of states entered.
    pub(super) fn tic(
        &mut self,
        attack: bool,
        alive: bool,
        inventory: &mut PlayerInventory,
    ) -> Option<WeaponAttack> {
        let mut fired = None;
        if self.weapon.tic() == StateTic::Entered {
            fired = self.run_weapon_action(attack, alive, inventory);
        }
        if let Some(flash) = &mut self.flash {
            match flash.tic() {
                StateTic::Continue => {}
                StateTic::Entered => {
                    if flash.action() == Some(ActionFunction::Light1) {
                        self.extra_light = 1;
                    }
                }
                StateTic::Remove => {
                    self.flash = None;
                    self.extra_light = 0;
                }
            }
        }
        fired
    }

    /// Whether the weapon started an attack since the last call.
    pub(super) fn take_noise(&mut self) -> bool {
        std::mem::take(&mut self.noise)
    }

    fn definition(&self) -> &'static ActorDefinition {
        self.weapon.definition()
    }

    fn run_weapon_action(
        &mut self,
        attack: bool,
        alive: bool,
        inventory: &mut PlayerInventory,
    ) -> Option<WeaponAttack> {
        match self.weapon.action()? {
            ActionFunction::WeaponReady => {
                self.weapon_ready(attack, alive, inventory)
            }
            ActionFunction::Raise => self.raise(attack, alive, inventory),
            ActionFunction::Lower => self.lower(attack, alive, inventory),
            ActionFunction::ReFire => self.refire(attack, alive, inventory),
            ActionFunction::FirePistol => self.fire_pistol(inventory),
            _ => None,
        }
    }

    /// Enters `label` and runs its first state's action function.
    fn set_state(
        &mut self,
        label: StateLabel,
        attack: bool,
        alive: bool,
        inventory: &mut PlayerInventory,
    ) -> Option<WeaponAttack> {
        self.weapon = ActorState::enter(self.definition(), label, 0)?;
        self.run_weapon_action(attack, alive, inventory)
    }

    /// `WeaponReady`: lowers the weapon once the player is dead, otherwise
    /// fires while attack is held.
    fn weapon_ready(
        &mut self,
        attack: bool,
        alive: bool,
        inventory: &mut PlayerInventory,
    ) -> Option<WeaponAttack> {
        if !alive {
            return self.set_state(
                StateLabel::Deselect,
                attack,
                alive,
                inventory,
            );
        }
        if attack {
            return self.fire(attack, alive, inventory);
        }
        None
    }

    /// `ReFire`: fires again while attack is held, counting the shots.
    fn refire(
        &mut self,
        attack: bool,
        alive: bool,
        inventory: &mut PlayerInventory,
    ) -> Option<WeaponAttack> {
        if attack && alive {
            self.refire = self.refire.saturating_add(1);
            return self.fire(attack, alive, inventory);
        }
        self.refire = 0;
        None
    }

    /// Classic `P_FireWeapon`: enters `Fire` and makes noise when there is
    /// enough ammo.
    fn fire(
        &mut self,
        attack: bool,
        alive: bool,
        inventory: &mut PlayerInventory,
    ) -> Option<WeaponAttack> {
        if !self.has_ammo(*inventory) {
            return None;
        }
        self.noise = true;
        self.set_state(StateLabel::Fire, attack, alive, inventory)
    }

    fn has_ammo(&self, inventory: PlayerInventory) -> bool {
        self.definition().weapon.is_none_or(|weapon| {
            weapon.ammo_type.is_none_or(|ammo| {
                inventory.ammo(ammo) >= u16::from(weapon.ammo_use)
            })
        })
    }

    /// `FirePistol`: uses ammo, shows the flash and fires one bullet,
    /// accurate unless attack has been held.
    fn fire_pistol(
        &mut self,
        inventory: &mut PlayerInventory,
    ) -> Option<WeaponAttack> {
        if let Some(weapon) = self.definition().weapon
            && let Some(ammo) = weapon.ammo_type
        {
            inventory.use_ammo(ammo, u16::from(weapon.ammo_use));
        }
        self.flash = ActorState::enter(self.definition(), StateLabel::Flash, 0);
        if self.flash.and_then(|flash| flash.action())
            == Some(ActionFunction::Light1)
        {
            self.extra_light = 1;
        }
        Some(WeaponAttack::Pistol { accurate: self.refire == 0 })
    }

    /// `Raise`: lifts the weapon until it is ready.
    fn raise(
        &mut self,
        attack: bool,
        alive: bool,
        inventory: &mut PlayerInventory,
    ) -> Option<WeaponAttack> {
        self.offset_y -= RAISE_SPEED;
        if self.offset_y > WEAPON_TOP {
            return None;
        }
        self.offset_y = WEAPON_TOP;
        self.set_state(StateLabel::Ready, attack, alive, inventory)
    }

    /// `Lower`: drops the weapon out of view, where it stays while the
    /// player is dead.
    fn lower(
        &mut self,
        attack: bool,
        alive: bool,
        inventory: &mut PlayerInventory,
    ) -> Option<WeaponAttack> {
        self.offset_y += RAISE_SPEED;
        if self.offset_y < WEAPON_BOTTOM {
            return None;
        }
        self.offset_y = WEAPON_BOTTOM;
        if !alive {
            return None;
        }
        self.set_state(StateLabel::Select, attack, alive, inventory)
    }
}

#[cfg(test)]
mod tests;
