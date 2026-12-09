//! Bullet puffs and blood, and the vertical movement of actors that are not
//! missiles.

use super::super::{MapPoint, RuntimeLevel};
use super::attack::{MISSILE_RANGE, WallHit};
use super::{ActorId, ActorState, RuntimeActorSpawn};
use crate::player::{ActorTracePoint, PositionQueryInput, query_position};
use redlink_definitions::actors::{ActorClass, StateLabel};

/// How far before the wall a bullet puff appears. Source: `4*FRACUNIT` in
/// `PTR_ShootTraverse`.
const PUFF_BEFORE_WALL: f64 = 4.0;
/// How far before the actor hit blood appears. Source: `10*FRACUNIT` in
/// `PTR_ShootTraverse`.
const BLOOD_BEFORE_BODY: f64 = 10.0;
/// Rise per tic of a new bullet puff.
const PUFF_RISE: f64 = 1.0;
/// Rise per tic of new blood, before gravity slows it.
const BLOOD_RISE: f64 = 2.0;
/// Fall per tic gravity adds. Source: `GRAVITY`.
const GRAVITY: f64 = 1.0;

impl RuntimeLevel {
    /// Classic `P_SpawnPuff` where a bullet from `start` toward `end` hits
    /// `wall`. A bullet that flies into the sky, or hits a wall between two
    /// sky ceilings, leaves none.
    pub(super) fn spawn_wall_puff(
        &mut self,
        start: ActorTracePoint,
        end: ActorTracePoint,
        wall: WallHit,
    ) {
        let (position, z) = trace_point(
            start,
            end,
            wall.fraction - PUFF_BEFORE_WALL / MISSILE_RANGE,
        );
        let Some(line) = self.line(wall.line) else { return };
        let (front, back) = (line.front, line.back);
        if let Some(front) = front.filter(|&front| self.has_sky_ceiling(front))
        {
            let above_sky = self
                .sector(front)
                .is_some_and(|sector| z > sector.ceiling_height);
            if above_sky || back.is_some_and(|back| self.has_sky_ceiling(back))
            {
                return;
            }
        }
        self.spawn_effect(ActorClass::BulletPuff, position, z, 0, PUFF_RISE);
    }

    /// Classic `P_SpawnBlood` before the actor a bullet hit at `fraction`.
    /// Smaller hits start later in the sequence: at the second state for 9
    /// to 12 damage and at the third below 9.
    pub(super) fn spawn_blood(
        &mut self,
        start: ActorTracePoint,
        end: ActorTracePoint,
        fraction: f64,
        damage: u16,
    ) {
        let (position, z) = trace_point(
            start,
            end,
            fraction - BLOOD_BEFORE_BODY / MISSILE_RANGE,
        );
        let index = match damage {
            9..=12 => 1,
            0..9 => 2,
            _ => 0,
        };
        self.spawn_effect(ActorClass::Blood, position, z, index, BLOOD_RISE);
    }

    /// Spawns a puff or blood at `z`, offset by up to 4 units either way,
    /// rising at `rise` units per tic, with its first state shortened by up
    /// to 3 tics.
    fn spawn_effect(
        &mut self,
        class: ActorClass,
        position: MapPoint,
        z: f64,
        index: u8,
        rise: f64,
    ) {
        let definition = class.definition();
        let first = f64::from(self.random.byte());
        let second = f64::from(self.random.byte());
        let Some(mut state) =
            ActorState::enter(definition, StateLabel::Spawn, index)
        else {
            return;
        };
        let spawn = RuntimeActorSpawn {
            position,
            feet_z: z + (first - second) / 64.0,
            radius: f64::from(definition.radius),
            height: f64::from(definition.height),
            health: definition.health,
            solid: false,
        };
        let Ok(id) = self.actors.spawn(spawn, false, None, None, 0) else {
            return;
        };
        state.shorten_tics(self.random.byte() & 3);
        if let Some(effect) = self.actors.get_mut(id) {
            effect.state = Some(state);
            effect.momentum = [0.0, 0.0, rise];
        }
    }

    /// Classic `P_ZMovement` for an actor that is not a missile: it moves by
    /// its vertical momentum and stops at the highest floor and the lowest
    /// ceiling its radius reaches. Above that floor, gravity pulls it down
    /// unless it has `NOGRAVITY`.
    pub(super) fn move_vertically(&mut self, id: ActorId) {
        let Some(actor) = self.actors.get(id) else { return };
        let Some(query) = query_position(
            self,
            PositionQueryInput {
                position: actor.position,
                feet_z: actor.feet_z,
                radius: actor.radius,
                height: actor.height,
                ignore_actor: Some(id),
            },
        ) else {
            return;
        };
        let (floor, ceiling) =
            (query.geometry.floor_z, query.geometry.ceiling_z);
        let no_gravity = actor
            .state
            .is_some_and(|state| state.definition().flags.no_gravity);
        let mut rise = actor.momentum[2];
        let mut feet_z = actor.feet_z + rise;
        if feet_z <= floor {
            feet_z = floor;
            rise = rise.max(0.0);
        } else if !no_gravity {
            rise = if rise == 0.0 { -2.0 * GRAVITY } else { rise - GRAVITY };
        }
        if feet_z + actor.height > ceiling {
            rise = rise.min(0.0);
            feet_z = ceiling - actor.height;
        }
        let position = actor.position;
        self.set_actor_pose(id, position, feet_z);
        if let Some(actor) = self.actors.get_mut(id) {
            actor.momentum[2] = rise;
            actor.grounded |= feet_z == floor && rise == 0.0;
        }
    }
}

/// The point at `fraction` along a bullet's path, and its height.
fn trace_point(
    start: ActorTracePoint,
    end: ActorTracePoint,
    fraction: f64,
) -> (MapPoint, f64) {
    let lerp = |from: f64, to: f64| from + (to - from) * fraction;
    (
        MapPoint {
            x: lerp(start.position.x, end.position.x),
            y: lerp(start.position.y, end.position.y),
        },
        lerp(start.z, end.z),
    )
}

#[cfg(test)]
mod tests;
