//! MBF21's action functions for weapons, which take arguments from their
//! state. Source: the MBF21 specification.

use redlink_definitions::actors::ActionFunction;

use super::{PlayerWeapon, WeaponAttack, WeaponInput, ready_ammo};
use crate::level::ActorState;

impl PlayerWeapon {
    /// The state that the action function of the current one goes to this time,
    /// if it goes to another than the next.
    pub(super) fn jump(
        &mut self,
        input: &mut WeaponInput<'_>,
    ) -> Option<ActorState> {
        let state = self.weapon;
        let number = state.arguments().get(1).unwrap_or_default();
        let jumps = match state.action()? {
            ActionFunction::WeaponJump => {
                i32::from(input.random.byte()) < number
            }
            ActionFunction::CheckAmmo => self.is_short_of(input, number),
            ActionFunction::RefireTo => {
                (number != 0 || self.check_ammo(input))
                    && input.attack
                    && input.alive
                    && input.inventory.pending_weapon().is_none()
            }
            _ => false,
        };
        if jumps { self.named_state() } else { None }
    }

    /// Whether there is less than `amount` of the weapon's ammunition, or than
    /// one attack needs for 0.
    fn is_short_of(&self, input: &WeaponInput<'_>, amount: i32) -> bool {
        let amount = if amount == 0 { self.one_attack(input) } else { amount };
        ready_ammo(input.inventory, self.game())
            .is_some_and(|ammo| i32::from(ammo) < amount)
    }

    /// The ammunition that one attack needs.
    fn one_attack(&self, input: &WeaponInput<'_>) -> i32 {
        let weapon = self.game().weapon(input.inventory.ready_weapon());
        i32::from(weapon.ammo_needed())
    }

    /// The state that the current one names in its first argument.
    fn named_state(&self) -> Option<ActorState> {
        let state = self.game().jump_from(self.weapon.id())?;
        ActorState::at(self.game(), self.weapon.class(), state)
    }

    /// Runs `action` if it is one of MBF21's that go on to the next state.
    pub(super) fn run_custom_action(
        &mut self,
        input: &mut WeaponInput<'_>,
        action: ActionFunction,
    ) {
        let arguments = self.weapon.arguments();
        match action {
            ActionFunction::ConsumeAmmo => {
                let amount = match arguments.get(0) {
                    None | Some(0) => self.one_attack(input),
                    Some(amount) => amount,
                };
                self.consume_ammo(input, amount);
            }
            ActionFunction::GunFlashTo => {
                if let Some(flash) = self.named_state() {
                    self.enter_flash(Some(flash));
                }
            }
            ActionFunction::WeaponAlert => self.noise = true,
            ActionFunction::WeaponProjectile
            | ActionFunction::WeaponBulletAttack
            | ActionFunction::WeaponMeleeAttack
            | ActionFunction::WeaponSound => {
                input.attacks.push(WeaponAttack::Custom { action, arguments });
            }
            _ => {}
        }
    }

    /// Takes `amount` of the weapon's ammunition, or adds to it if below 0,
    /// even past what the player can carry.
    fn consume_ammo(&self, input: &mut WeaponInput<'_>, amount: i32) {
        let weapon = self.game().weapon(input.inventory.ready_weapon());
        let Some(kind) = weapon.ammo_type else { return };
        let left = i32::from(input.inventory.ammo(kind)).saturating_sub(amount);
        let left = u16::try_from(left.max(0)).unwrap_or(u16::MAX);
        input.inventory.set_ammo(kind, left);
    }
}

#[cfg(test)]
mod tests;
