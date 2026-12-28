//! MBF21's attacks, which take damage, spread and more from their state, so
//! that a patch can give them to any monster. Source: the MBF21 specification.

use super::jumps::fixed;
use crate::level::{
    ActorId, ActorTarget, RuntimeActor, RuntimeLevel, SightBody,
};
use redlink_definitions::StateArguments;
use redlink_definitions::actors::ActionFunction;

/// The steepest a bullet may be tilted, so that its slope stays a number.
const MAX_TILT_DEGREES: f64 = 89.9;

/// `base` damage times a roll of a die.
#[derive(Clone, Copy)]
pub(super) struct DamageRoll {
    base: i32,
    sides: i32,
}

impl DamageRoll {
    /// The two arguments from `first` on, or the `usual` base and sides.
    pub(super) fn from_arguments(
        arguments: StateArguments,
        first: usize,
        usual: [i32; 2],
    ) -> Self {
        let [base, sides] = usual;
        Self {
            base: arguments.get(first).unwrap_or(base),
            sides: arguments.get(first + 1).unwrap_or(sides),
        }
    }

    pub(super) fn roll(self, level: &mut RuntimeLevel) -> u16 {
        let byte = i32::from(level.random_mut().byte());
        let damage = self.base.saturating_mul(byte % self.sides.max(1) + 1);
        amount(damage)
    }
}

/// A patch's number as an amount, which is never below 0.
pub(super) fn amount(number: i32) -> u16 {
    u16::try_from(number.max(0)).unwrap_or(u16::MAX)
}

/// How far a bullet of the state with these arguments may stray sideways and
/// up and down, in degrees, and how many there are.
#[derive(Clone, Copy)]
pub(super) struct Volley {
    spread: [f64; 2],
    pub(super) bullets: i32,
}

impl Volley {
    pub(super) fn from_arguments(arguments: StateArguments) -> Self {
        Self {
            spread: [0, 1].map(|index| fixed(arguments, index)),
            bullets: arguments.get(2).unwrap_or(1),
        }
    }

    /// How far the next bullet strays: an angle in degrees and a slope.
    /// Source: `P_RandomHitscanAngle`, `P_RandomHitscanSlope`.
    pub(super) fn stray(self, level: &mut RuntimeLevel) -> [f64; 2] {
        let [turn, tilt] = self.spread.map(|spread| {
            spread * level.random_mut().difference() / f64::from(u8::MAX)
        });
        let tilt = tilt.clamp(-MAX_TILT_DEGREES, MAX_TILT_DEGREES);
        [turn, tilt.to_radians().tan()]
    }
}

impl RuntimeLevel {
    /// Runs one of these attacks for actor `id` with its state's `arguments`.
    pub(super) fn custom_attack(
        &mut self,
        id: ActorId,
        action: ActionFunction,
        arguments: StateArguments,
        player: Option<SightBody>,
    ) {
        match action {
            ActionFunction::MonsterMeleeAttack => {
                self.custom_melee(id, arguments, player);
            }
            ActionFunction::MonsterBulletAttack => {
                self.custom_bullets(id, arguments, player);
            }
            ActionFunction::RadiusDamage => {
                let [damage, radius] =
                    [0, 1].map(|it| amount(arguments.get(it).unwrap_or(0)));
                self.radius_damage(id, damage, radius, player);
            }
            ActionFunction::NoiseAlert => {
                let target =
                    self.actor(id).and_then(RuntimeActor::owner_or_target);
                if target == Some(ActorTarget::Player)
                    && let Some(player) = player
                {
                    self.noise_alert(player.position);
                }
            }
            _ => {}
        }
    }

    fn custom_melee(
        &mut self,
        id: ActorId,
        arguments: StateArguments,
        player: Option<SightBody>,
    ) {
        let Some((target, _)) = self.face_target(id, player) else { return };
        let Some(actor) = self.actor(id) else { return };
        let reaches = match arguments.get(3) {
            None | Some(0) => self.in_melee_range(actor, target),
            Some(_) => self.within_reach(actor, target, fixed(arguments, 3)),
        };
        if !reaches {
            return;
        }
        let sound = self.numbered_sound(arguments.get(2).unwrap_or(0));
        self.actor_sound(id, |_| sound);
        let damage =
            DamageRoll::from_arguments(arguments, 0, [3, 8]).roll(self);
        self.hit_target(id, damage, player);
    }

    fn custom_bullets(
        &mut self,
        id: ActorId,
        arguments: StateArguments,
        player: Option<SightBody>,
    ) {
        let Some((target, angle)) = self.face_target(id, player) else {
            return;
        };
        let sound = self
            .actor(id)
            .and_then(RuntimeActor::state)
            .map(|state| state.definition().sounds.attack)
            .and_then(|sound| self.definitions().sound(sound));
        self.actor_sound(id, |_| sound);
        let slope = self.aim_slope(id, target);
        let volley = Volley::from_arguments(arguments);
        let roll = DamageRoll::from_arguments(arguments, 3, [3, 5]);
        for _ in 0..volley.bullets {
            let damage = roll.roll(self);
            let [turn, tilt] = volley.stray(self);
            self.fire_bullet(id, angle + turn, slope + tilt, damage, player);
        }
    }
}

#[cfg(test)]
mod tests;
