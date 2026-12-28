//! MBF21's attacks of the player's weapons, which take damage, spread and more
//! from their state. They use no ammunition, show no flash and play no sound
//! of their own. Source: the MBF21 specification.

use super::attack::{MISSILE_RANGE, ShotPath, angle_between};
use super::custom_attacks::{DamageRoll, Volley, amount};
use super::jumps::fixed;
use super::player_attack::{SPREAD_STEP_DEGREES, player_shot_start};
use super::projectiles::Course;
use crate::level::{ActorTarget, RuntimeLevel, SightBody};
use redlink_definitions::actors::ActionFunction;
use redlink_definitions::{StateArguments, StateId};

/// The player as the shooter of one of these attacks.
#[derive(Clone, Copy)]
pub(crate) struct CustomShooter {
    pub(crate) body: SightBody,
    /// Where the player looks: an angle in degrees and a slope.
    pub(crate) aim: (f64, f64),
    pub(crate) berserk: bool,
}

impl RuntimeLevel {
    /// Runs `action` of the player's weapon with its state's `arguments`.
    /// Returns the angle that a blow turns the player to.
    pub(crate) fn custom_player_attack(
        &mut self,
        player: CustomShooter,
        action: ActionFunction,
        arguments: StateArguments,
    ) -> Option<f64> {
        match action {
            ActionFunction::WeaponProjectile => {
                self.custom_player_projectile(player, arguments);
            }
            ActionFunction::WeaponBulletAttack => {
                self.custom_player_bullets(player, arguments);
            }
            ActionFunction::WeaponMeleeAttack => {
                return self.custom_player_melee(player, arguments);
            }
            ActionFunction::WeaponSound => {
                let sound = self.numbered_sound(arguments.get(0)?)?;
                if arguments.get(1).unwrap_or_default() == 0 {
                    self.emit_player_sound(sound);
                } else {
                    self.emit_centered_sound(sound);
                }
            }
            _ => {}
        }
        None
    }

    /// Fires a missile that leaves by its [`Course`] and seeks whom autoaim
    /// found.
    fn custom_player_projectile(
        &mut self,
        player: CustomShooter,
        arguments: StateArguments,
    ) {
        let Some(class) = self.thing_class(arguments.get(0)) else { return };
        let (facing, _) = player.aim;
        let found = self.autoaim(player_shot_start(player.body), facing);
        let aim = found.map_or(player.aim, |aim| (aim.angle, aim.slope));
        let Some(missile) = self.launch_player_missile(player.body, aim, class)
        else {
            return;
        };
        let course = Course::from_arguments(arguments);
        self.set_course(missile, class, course, facing);
        if let Some(missile) = self.actor_mut(missile) {
            missile.seek(found.map(|aim| ActorTarget::Actor(aim.target)));
        }
    }

    fn custom_player_bullets(
        &mut self,
        player: CustomShooter,
        arguments: StateArguments,
    ) {
        let (angle, view_slope) = player.aim;
        let start = player_shot_start(player.body);
        let slope = self.bullet_slope(start, angle, view_slope);
        let volley = Volley::from_arguments(arguments);
        let roll = DamageRoll::from_arguments(arguments, 3, [5, 3]);
        for _ in 0..volley.bullets {
            let damage = roll.roll(self);
            let [turn, tilt] = volley.stray(self);
            let path =
                ShotPath::new(start, angle + turn, slope + tilt, MISSILE_RANGE);
            self.player_line_attack(player.body, path, damage, None);
        }
    }

    /// Hits what is in front of the player and returns the angle that faces
    /// it.
    fn custom_player_melee(
        &mut self,
        player: CustomShooter,
        arguments: StateArguments,
    ) -> Option<f64> {
        let usual = self.player_melee_range();
        let (range, puff) = match arguments.get(4) {
            None | Some(0) => (usual, Some(StateId::PUNCH_PUFF)),
            Some(_) => (fixed(arguments, 4), None),
        };
        let mut damage =
            DamageRoll::from_arguments(arguments, 0, [2, 10]).roll(self);
        if player.berserk && arguments.get(2).is_some() {
            let raised = f64::from(damage) * fixed(arguments, 2);
            #[expect(
                clippy::cast_possible_truncation,
                reason = "`as` keeps it within range"
            )]
            let raised = raised as i32;
            damage = amount(raised);
        }
        let angle =
            player.aim.0 + self.random_mut().difference() * SPREAD_STEP_DEGREES;
        let start = player_shot_start(player.body);
        let aim = self.aim_line(start, angle, range);
        let slope = aim.map_or(0.0, |(_, slope)| slope);
        let path = ShotPath::new(start, angle, slope, range);
        self.player_line_attack(player.body, path, damage, puff);
        let target = self.actor(aim?.0)?.position();
        let sound = arguments.get(3).and_then(|it| self.numbered_sound(it));
        if let Some(sound) = sound {
            self.emit_player_sound(sound);
        }
        Some(angle_between(player.body.position, target))
    }
}

#[cfg(test)]
mod tests;
