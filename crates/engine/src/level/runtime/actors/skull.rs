//! The lost soul's charge.

use super::super::{MapPoint, RuntimeLevel, SightBody};
use super::ActorId;
use super::actions::approx_distance;
use super::momentum::next_move_step;
use crate::player::{PositionQueryInput, query_position};
use redlink_definitions::actors::StateLabel;

/// Charge speed in map units per tic. Source: `SKULLSPEED`.
const SKULL_SPEED: f64 = 20.0;

/// What a charging lost soul met on one step.
enum Contact {
    Nothing,
    Wall,
    Actor(ActorId),
    Player,
}

impl RuntimeLevel {
    /// `SkullAttack`: charges at the target at 20 units per tic, rising or
    /// falling to reach its middle. Source: `MF_SKULLFLY`.
    pub(super) fn skull_attack(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) {
        let Some((target, angle)) = self.face_target(id, player) else {
            return;
        };
        let Some(actor) = self.actors.get_mut(id) else { return };
        let (sin, cos) = angle.to_radians().sin_cos();
        let distance = approx_distance(
            target.position.x - actor.position.x,
            target.position.y - actor.position.y,
        );
        let tics = (distance / SKULL_SPEED).floor().max(1.0);
        let rise = (target.feet_z + target.height / 2.0 - actor.feet_z) / tics;
        actor.momentum = [SKULL_SPEED * cos, SKULL_SPEED * sin, rise];
        actor.skull_fly = true;
    }

    /// Classic movement of a charging lost soul for one tic. It keeps its
    /// speed, rams the first body it meets and stops at walls, ending the
    /// charge on the next tic; the floor bounces it.
    pub(super) fn fly_skull(&mut self, id: ActorId, player: Option<SightBody>) {
        let Some(actor) = self.actors.get(id) else { return };
        let [mut dx, mut dy, _] = actor.momentum;
        if dx == 0.0 && dy == 0.0 {
            self.end_charge(id, player);
            return;
        }
        let positive_only = self.profile.flags.positive_moves_split_only;
        while dx != 0.0 || dy != 0.0 {
            let (step_x, step_y) =
                next_move_step(&mut dx, &mut dy, positive_only);
            match self.skull_step(id, [step_x, step_y], player) {
                Contact::Nothing => {}
                Contact::Wall => {
                    if let Some(actor) = self.actors.get_mut(id) {
                        actor.momentum[0] = 0.0;
                        actor.momentum[1] = 0.0;
                    }
                    break;
                }
                Contact::Actor(victim) => {
                    self.ram(id, Some(victim), player);
                    return;
                }
                Contact::Player => {
                    self.ram(id, None, player);
                    return;
                }
            }
        }
        self.skull_fall(id);
    }

    fn skull_step(
        &mut self,
        id: ActorId,
        [dx, dy]: [f64; 2],
        player: Option<SightBody>,
    ) -> Contact {
        let Some(actor) = self.actors.get(id) else { return Contact::Wall };
        let destination =
            MapPoint { x: actor.position.x + dx, y: actor.position.y + dy };
        let blocking_actor = query_position(
            self,
            PositionQueryInput {
                position: destination,
                feet_z: actor.feet_z,
                radius: actor.radius,
                height: actor.height,
                ignore_actor: Some(id),
                missile: false,
            },
        )
        .and_then(|query| query.blocking_actor);
        if let Some(victim) = blocking_actor {
            return Contact::Actor(victim);
        }
        if player.is_some_and(|player| {
            super::chase::overlaps_player(actor, destination, player)
        }) {
            return Contact::Player;
        }
        let Some(flags) = actor.state.map(|state| state.definition().flags)
        else {
            return Contact::Wall;
        };
        let from = actor.position;
        let feet_z = actor.feet_z;
        if self.try_move(actor, destination, flags, player).is_err() {
            return Contact::Wall;
        }
        self.set_actor_pose(id, destination, feet_z);
        self.cross_special_lines(id, from, player);
        Contact::Nothing
    }

    /// Classic `PIT_CheckThing` for a charging lost soul: the body it hit
    /// takes 1 to 8 times its damage, and the charge ends.
    fn ram(
        &mut self,
        id: ActorId,
        victim: Option<ActorId>,
        player: Option<SightBody>,
    ) {
        let multiplier = self
            .actors
            .get(id)
            .and_then(|actor| actor.state)
            .map_or(0, |state| u16::from(state.definition().damage));
        let damage = (u16::from(self.random.byte() % 8) + 1) * multiplier;
        match victim {
            Some(victim) => self.damage_by_actor(victim, damage, id, player),
            None => self.hit_player(id, damage),
        }
        self.end_charge(id, player);
    }

    /// Stops the charge and returns to the `Spawn` state.
    fn end_charge(&mut self, id: ActorId, player: Option<SightBody>) {
        let Some(actor) = self.actors.get_mut(id) else { return };
        actor.skull_fly = false;
        actor.momentum = [0.0; 3];
        self.enter_label(id, StateLabel::Spawn, player);
    }

    /// Classic `P_ZMovement` for a charging lost soul: the floor bounces it
    /// and the ceiling stops its rise.
    fn skull_fall(&mut self, id: ActorId) {
        let Some(actor) = self.actors.get(id) else { return };
        let Some(query) = query_position(
            self,
            PositionQueryInput {
                position: actor.position,
                feet_z: actor.feet_z,
                radius: actor.radius,
                height: actor.height,
                ignore_actor: Some(id),
                missile: false,
            },
        ) else {
            return;
        };
        let (floor, ceiling) =
            (query.geometry.floor_z, query.geometry.ceiling_z);
        let mut rise = actor.momentum[2];
        let mut feet_z = actor.feet_z + rise;
        if feet_z <= floor {
            feet_z = floor;
            rise = (-rise).max(0.0);
        }
        if feet_z + actor.height > ceiling {
            feet_z = (ceiling - actor.height).max(floor);
            rise = -rise.min(0.0);
        }
        let position = actor.position;
        self.set_actor_pose(id, position, feet_z);
        if let Some(actor) = self.actors.get_mut(id) {
            actor.momentum[2] = rise;
        }
    }
}

#[cfg(test)]
mod tests;
