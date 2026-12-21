//! The revenant's homing missile.

use super::actions::approx_distance;
use super::attack::angle_between;
use super::whole_degrees;
use crate::level::{ActorId, MapPoint, RuntimeLevel, SightBody};
use redlink_definitions::actors::ActorClass;

/// Extra height the revenant fires its missile from. Source: `16*FRACUNIT`
/// in `A_SkelMissile`.
const SKEL_MISSILE_RAISE: f64 = 16.0;
/// Level tics between a tracer's adjustments. Source: `gametic & 3`.
const TRACER_INTERVAL: u32 = 4;
/// Most a tracer turns per adjustment. Source: `TRACEANGLE`.
const TRACER_TURN_DEGREES: f64 = 16.875;
/// Height above its target's feet that a tracer steers toward.
const TRACER_AIM_HEIGHT: f64 = 40.0;
/// Change of a tracer's vertical momentum per adjustment.
const TRACER_CLIMB: f64 = 1.0 / 8.0;

impl RuntimeLevel {
    /// `SkelMissile`: faces the target and fires a tracer at it from 16
    /// units higher than other missiles, one more move ahead.
    pub(super) fn skel_missile(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) {
        let Some((target, _)) = self.face_target(id, player) else { return };
        let seeks = self.actor(id).and_then(|actor| actor.target);
        let class = ActorClass::RevenantTracer;
        let Some(missile) = self.spawn_raised_missile(
            id,
            class,
            target,
            player,
            SKEL_MISSILE_RAISE,
        ) else {
            return;
        };
        let Some(tracer) = self.actor_mut(missile) else { return };
        tracer.target = seeks;
        let [dx, dy, _] = tracer.momentum;
        let ahead = MapPoint {
            x: tracer.position().x + dx,
            y: tracer.position().y + dy,
        };
        let feet_z = tracer.feet_z;
        self.set_actor_pose(missile, ahead, feet_z);
    }

    /// `Tracer`: every fourth level tic, leaves a trail and steers toward
    /// the live target: up to 16.875 degrees sideways, and 1/8 unit per tic
    /// up or down toward 40 units above the target's feet.
    pub(super) fn tracer(&mut self, id: ActorId, player: Option<SightBody>) {
        if !self.level_tics().is_multiple_of(TRACER_INTERVAL) {
            return;
        }
        let Some(tracer) = self.actor(id) else { return };
        let (position, feet_z) = (tracer.position(), tracer.feet_z);
        let [dx, dy, dz] = tracer.momentum;
        let speed = tracer
            .state
            .map_or(0.0, |state| f64::from(state.definition().speed));
        self.spawn_tracer_trail(position, feet_z, [dx, dy]);
        let Some(target) = self.target_body(id, player) else { return };
        let heading = dy.atan2(dx).to_degrees();
        let off = (angle_between(position, target.position) - heading)
            .rem_euclid(360.0);
        let turn = if off > 180.0 { off - 360.0 } else { off };
        let heading =
            heading + turn.clamp(-TRACER_TURN_DEGREES, TRACER_TURN_DEGREES);
        let (sin, cos) = heading.to_radians().sin_cos();
        let distance = approx_distance(
            target.position.x - position.x,
            target.position.y - position.y,
        );
        let flight_tics = (distance / speed).trunc().max(1.0);
        let slope = (target.feet_z + TRACER_AIM_HEIGHT - feet_z) / flight_tics;
        let climb = if slope < dz { -TRACER_CLIMB } else { TRACER_CLIMB };
        if let Some(tracer) = self.actor_mut(id) {
            tracer.momentum = [speed * cos, speed * sin, dz + climb];
            tracer.angle_degrees = whole_degrees(heading);
        }
    }
}

#[cfg(test)]
mod tests;
