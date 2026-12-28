//! What the live monsters, missiles and effects of a level do, and the
//! tic that moves them and runs their states.

use crate::level::{ActorId, RuntimeLevel, SightBody, SkillLevel, StateTic};

mod actions;
mod archvile;
mod attack;
mod boss_death;
mod bounce;
mod brain;
mod caution;
mod chase;
mod crush;
mod custom_attacks;
mod custom_player_attacks;
mod damage;
mod effects;
mod fatso;
mod flags;
mod friends;
mod jumps;
mod ledges;
mod missile;
mod momentum;
mod noise;
mod pain_elemental;
mod player_attack;
mod projectiles;
mod pursuit;
mod respawn;
mod revenant;
mod ripper;
mod skull;
mod splash;
mod state_arguments;
mod teleport;
mod torque;
mod touch;
mod tracer_search;
mod voodoo;

pub(crate) use custom_player_attacks::CustomShooter;
pub(crate) use momentum::CORPSE_SLIDE_SPEED;

/// An angle in degrees as the whole degree `0..360` an actor faces.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the angle is in 0..=360 after rem_euclid"
)]
pub(super) fn whole_degrees(angle_degrees: f64) -> u16 {
    angle_degrees.rem_euclid(360.0).round() as u16 % 360
}

impl RuntimeLevel {
    /// Advances every actor's state by one tic, runs the action functions of
    /// states entered and removes actors whose sequence ends in `Stop`.
    /// `player` is the live player's body that monsters look for.
    pub(crate) fn step_actors(&mut self, player: Option<SightBody>) {
        // Actors spawned during the tic first act on the next one.
        let ids = self.start_actor_tic();
        for &id in &ids {
            if self.move_for_tic(id, player) {
                self.advance_state(id, player);
            }
        }
        self.end_actor_tic(ids);
    }

    /// Moves actor `id` by its momentum for one tic: a charging lost soul
    /// flies, a missile flies, anything else with a state slides and falls.
    /// Returns whether the actor is still there to count down its state;
    /// a missile that hit something is not.
    fn move_for_tic(&mut self, id: ActorId, player: Option<SightBody>) -> bool {
        let Some(actor) = self.actor(id) else { return false };
        let missile = actor.flags().missile;
        let touchy = actor.flags().touchy;
        let falls = !actor.flags().no_gravity && !actor.grounded;
        if actor.skull_fly {
            self.fly_skull(id, player);
        } else if missile {
            let flies = actor.momentum != [0.0; 3] || falls;
            if flies && !self.fly_missile(id, player) {
                return false;
            }
        } else {
            if actor.momentum[0] != 0.0 || actor.momentum[1] != 0.0 {
                self.move_horizontally(id, player);
            }
            let falls = self.actor(id).is_some_and(|actor| {
                actor.momentum[2] != 0.0 || !actor.grounded
            });
            if falls {
                self.move_vertically(id, player);
            }
        }
        if touchy {
            self.arm_at_rest(id);
        }
        if self.profile().objects_tip_over_ledges() {
            self.tip_over_ledge(id);
        }
        !self.profile().has_mbf21_specials() || self.survives_floor(id, player)
    }

    /// Counts down the state of actor `id` and enters the next one when it
    /// runs out. A state that lasts forever counts toward a respawn instead.
    fn advance_state(&mut self, id: ActorId, player: Option<SightBody>) {
        let lasts_forever = self
            .actor(id)
            .and_then(|actor| actor.state)
            .is_some_and(|state| state.tics() == -1);
        if lasts_forever {
            self.count_down_respawn(id, player);
            return;
        }
        let Some(state) =
            self.actor_mut(id).and_then(|actor| actor.state.as_mut())
        else {
            return;
        };
        match state.tic() {
            StateTic::Continue => {}
            StateTic::Entered => {
                let entered = *state;
                self.run_entered_state(id, entered, player);
            }
            StateTic::Remove => {
                self.remove_actor(id);
            }
        }
    }

    /// `damage` after the easiest skill halves what the player takes.
    pub(crate) const fn player_damage(&self, damage: u16) -> u16 {
        if matches!(self.skill(), SkillLevel::Baby) {
            damage >> 1
        } else {
            damage
        }
    }
}
