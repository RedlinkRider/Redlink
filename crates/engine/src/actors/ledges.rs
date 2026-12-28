//! How monsters deal with ledges they would not walk off.

use crate::level::{
    ActorId, MAX_STEP_HEIGHT, MapPoint, RuntimeActor, RuntimeLevel, SightBody,
    approx_distance, query_position,
};
use redlink_definitions::actors::ActorClass;

/// MBF's dog. Source: `MT_DOGS`.
const DOG: ActorClass = ActorClass::Thing(140);
/// How far from its friend a dog jumps down to it. Source: `P_SmartMove`.
const JUMP_DISTANCE: f64 = 144.0;
/// How far down a dog jumps. Source: `P_TryMove`.
const JUMP_HEIGHT: f64 = 128.0;
/// The random byte below which a dog jumps.
const JUMP_ROLL: u8 = 235;

impl RuntimeLevel {
    /// The way back for actor `id` if it hangs over a ledge, as it may after
    /// a push: away from every ledge it touches. Source: `P_AvoidDropoff`.
    pub(super) fn away_from_ledge(&self, id: ActorId) -> Option<[f64; 2]> {
        if !self.profile().monsters_step_back_from_ledges() {
            return None;
        }
        let actor = self.actor(id)?;
        let flags = actor.flags();
        if flags.dropoff || flags.float {
            return None;
        }
        let query = query_position(self, actor.body_at(actor.position()))?;
        let floor = query.geometry.floor_z;
        if floor - query.dropoff_z <= MAX_STEP_HEIGHT || actor.feet_z > floor {
            return None;
        }
        let mut away = [0.0; 2];
        for &index in query.contacted_lines.iter() {
            let line = self.line(index)?;
            let Some((front, back)) = self.line_sectors(line) else {
                continue;
            };
            let [front, back] = [front.floor_height, back.floor_height];
            let drops = |from: f64, to: f64| {
                from == actor.feet_z && from - to > MAX_STEP_HEIGHT
            };
            // The back of a line is on its left.
            let toward_back = if drops(back, front) {
                1.0
            } else if drops(front, back) {
                -1.0
            } else {
                continue;
            };
            let along = [line.end.x - line.start.x, line.end.y - line.start.y];
            let length = along[0].hypot(along[1]);
            if length > 0.0 {
                away[0] -= along[1] / length * toward_back * 32.0;
                away[1] += along[0] / length * toward_back * 32.0;
            }
        }
        (away != [0.0; 2]).then_some(away)
    }

    /// Whether a ledge stops `actor` from a place whose floor is `floor` and
    /// whose lowest floor in reach is `lowest`. Source: `P_TryMove`.
    pub(super) fn refuses_ledge(
        &self,
        actor: &RuntimeActor,
        floor: f64,
        lowest: f64,
    ) -> bool {
        if !self.profile().monsters_climb_steep_stairs() {
            return floor - lowest > MAX_STEP_HEIGHT;
        }
        query_position(self, actor.body_at(actor.position())).is_none_or(
            |here| {
                here.geometry.floor_z - floor > MAX_STEP_HEIGHT
                    || here.dropoff_z - lowest > MAX_STEP_HEIGHT
            },
        )
    }

    /// Whether `actor` is a dog on its way down to `floor`, which falls rather
    /// than walks there. Source: `felldown` in MBF.
    pub(super) fn falls_free(&self, actor: &RuntimeActor, floor: f64) -> bool {
        self.profile().dogs_jump_down()
            && is_dog(actor)
            && actor.feet_z - floor > MAX_STEP_HEIGHT
    }

    /// Whether actor `id` is a dog that jumps down at `destination` to the
    /// friend it follows, who stands below. Source: `P_SmartMove` in MBF.
    pub(super) fn jumps_to_friend(
        &mut self,
        id: ActorId,
        destination: MapPoint,
        player: Option<SightBody>,
    ) -> bool {
        let Some(actor) = self.actor(id) else { return false };
        if !is_dog(actor)
            || !self.profile().dogs_jump_down()
            || !self.follows_friend(actor)
        {
            return false;
        }
        let Some(friend) = self.target_body(id, player) else { return false };
        let from = actor.position();
        let away = approx_distance(
            friend.position.x - from.x,
            friend.position.y - from.y,
        );
        let body = actor.body_at(destination);
        let below = query_position(self, body).is_some_and(|there| {
            there.geometry.floor_z - there.dropoff_z <= JUMP_HEIGHT
                && friend.feet_z <= there.dropoff_z
        });
        below && away < JUMP_DISTANCE && self.random_mut().byte() < JUMP_ROLL
    }
}

fn is_dog(actor: &RuntimeActor) -> bool {
    actor.state().is_some_and(|state| state.class() == DOG)
}

#[cfg(test)]
mod tests;
