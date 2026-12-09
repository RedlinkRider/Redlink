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
/// Pellets in one shotgun blast. Source: `A_FireShotgun`.
const SHOTGUN_PELLETS: u8 = 7;
/// Most zero-tic states a weapon passes through in one tic.
const MAX_ZERO_TIC_STATES: usize = 8;

/// An attack the weapon fired this tic, for the world to resolve.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WeaponAttack {
    /// `count` bullets along the autoaimed line; spread unless `accurate`.
    /// Source: `P_GunShot`.
    GunShots { count: u8, accurate: bool },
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
    #[cfg(test)]
    pub(super) fn pistol() -> Option<Self> {
        Self::bring_up(&mut PlayerInventory::new())
    }

    /// The pending weapon, or else the one in hand, starting lowered and
    /// raising. Source: `P_BringUpWeapon`.
    pub(super) fn bring_up(inventory: &mut PlayerInventory) -> Option<Self> {
        let class =
            inventory.bring_up_weapon().class().unwrap_or(ActorClass::Pistol);
        let weapon =
            ActorState::enter(class.definition(), StateLabel::Select, 0)?;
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
            fired = self.run_entered(attack, alive, inventory);
        }
        if let Some(flash) = &mut self.flash {
            match flash.tic() {
                StateTic::Continue => {}
                StateTic::Entered => {
                    if let Some(light) = flash.action().and_then(flash_light) {
                        self.extra_light = light;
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

    /// Runs the entered state's action function and passes through the
    /// zero-tic states that follow, as classic `P_SetPsprite` does.
    fn run_entered(
        &mut self,
        attack: bool,
        alive: bool,
        inventory: &mut PlayerInventory,
    ) -> Option<WeaponAttack> {
        let mut fired = None;
        for _ in 0..MAX_ZERO_TIC_STATES {
            let entered = self.weapon;
            fired = self.run_weapon_action(attack, alive, inventory).or(fired);
            if self.weapon != entered || self.weapon.tics() != 0 {
                break;
            }
            let Some(next) = self.weapon.following() else { break };
            self.weapon = next;
        }
        fired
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
            ActionFunction::FirePistol => {
                let accurate = self.refire == 0;
                self.fire_gun(inventory, 0, 1, accurate)
            }
            ActionFunction::FireShotgun => {
                self.fire_gun(inventory, 0, SHOTGUN_PELLETS, false)
            }
            ActionFunction::FireCGun => self.fire_chaingun(inventory),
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
        self.run_entered(attack, alive, inventory)
    }

    /// `WeaponReady`: lowers the weapon to change it or once the player is
    /// dead, otherwise fires while attack is held.
    fn weapon_ready(
        &mut self,
        attack: bool,
        alive: bool,
        inventory: &mut PlayerInventory,
    ) -> Option<WeaponAttack> {
        if !alive || inventory.pending_weapon().is_some() {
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

    /// `ReFire`: fires again while attack is held and no change is
    /// pending, counting the shots; otherwise changes weapon if out of ammo.
    fn refire(
        &mut self,
        attack: bool,
        alive: bool,
        inventory: &mut PlayerInventory,
    ) -> Option<WeaponAttack> {
        if attack && alive && inventory.pending_weapon().is_none() {
            self.refire = self.refire.saturating_add(1);
            return self.fire(attack, alive, inventory);
        }
        self.refire = 0;
        self.check_ammo(attack, alive, inventory);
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
        if !self.check_ammo(attack, alive, inventory) {
            return None;
        }
        self.noise = true;
        self.set_state(StateLabel::Fire, attack, alive, inventory)
    }

    /// Classic `P_CheckAmmo`: whether there is ammo for an attack; if not,
    /// picks another weapon and lowers this one.
    fn check_ammo(
        &mut self,
        attack: bool,
        alive: bool,
        inventory: &mut PlayerInventory,
    ) -> bool {
        if self.has_ammo(*inventory) {
            return true;
        }
        inventory.change_for_ammo();
        if inventory.pending_weapon().is_some() {
            self.set_state(StateLabel::Deselect, attack, alive, inventory);
        }
        false
    }

    fn has_ammo(&self, inventory: PlayerInventory) -> bool {
        self.definition().weapon.is_none_or(|weapon| {
            weapon.ammo_type.is_none_or(|ammo| {
                inventory.ammo(ammo) >= u16::from(weapon.ammo_use)
            })
        })
    }

    /// `FireCGun`: fires one bullet, accurate unless attack has been held,
    /// with the flash frame matching the firing frame; nothing without
    /// ammo.
    fn fire_chaingun(
        &mut self,
        inventory: &mut PlayerInventory,
    ) -> Option<WeaponAttack> {
        if !self.has_ammo(*inventory) {
            return None;
        }
        let accurate = self.refire == 0;
        self.fire_gun(inventory, self.weapon.index(), 1, accurate)
    }

    /// Uses one attack's ammo, shows the flash from its state `flash_index`
    /// and fires `count` bullets. Source: `A_FirePistol`, `A_FireShotgun`.
    fn fire_gun(
        &mut self,
        inventory: &mut PlayerInventory,
        flash_index: u8,
        count: u8,
        accurate: bool,
    ) -> Option<WeaponAttack> {
        if let Some(weapon) = self.definition().weapon
            && let Some(ammo) = weapon.ammo_type
        {
            inventory.use_ammo(ammo, u16::from(weapon.ammo_use));
        }
        self.flash = ActorState::enter(
            self.definition(),
            StateLabel::Flash,
            flash_index,
        );
        if let Some(light) =
            self.flash.and_then(|flash| flash.action()).and_then(flash_light)
        {
            self.extra_light = light;
        }
        Some(WeaponAttack::GunShots { count, accurate })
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
    /// player is dead, and then raises the pending weapon.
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
        let class = inventory.bring_up_weapon().class()?;
        self.weapon =
            ActorState::enter(class.definition(), StateLabel::Select, 0)?;
        self.run_entered(attack, alive, inventory)
    }
}

/// The view light a flash state's action function adds. Source: `A_Light1`,
/// `A_Light2`.
const fn flash_light(action: ActionFunction) -> Option<u8> {
    match action {
        ActionFunction::Light1 => Some(1),
        ActionFunction::Light2 => Some(2),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
