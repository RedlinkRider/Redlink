//! The player's hitscan attacks.

use super::super::{MapPoint, RuntimeLevel, SightBody};
use super::RuntimeActor;
use super::attack::{MAX_AIM_SLOPE, MISSILE_RANGE, SHOT_ABOVE_MIDDLE};
use crate::level::line_trace;
use crate::player::{ActorTracePoint, segment_circle_fractions, trace_actors};

/// Reach of the player's autoaim. Source: `16*64*FRACUNIT` in
/// `P_BulletSlope`.
const AUTOAIM_RANGE: f64 = 1024.0;
/// Turn to either side that autoaim also tries: 2^26 of a 2^32 turn.
const AUTOAIM_TURN_DEGREES: f64 = 360.0 / 64.0;
/// Player bullet spread per unit of random difference: 2^18 of a 2^32 turn.
const SPREAD_STEP_DEGREES: f64 = 360.0 / 16384.0;

impl RuntimeLevel {
    /// `count` bullets as classic `P_BulletSlope` and `P_GunShot` fire
    /// them: autoaimed once, 5 to 15 damage each, and spread unless
    /// `accurate`.
    pub(crate) fn fire_player_bullets(
        &mut self,
        player: SightBody,
        angle_degrees: f64,
        count: u8,
        accurate: bool,
    ) {
        let start = ActorTracePoint {
            position: player.position,
            z: player.feet_z + player.height / 2.0 + SHOT_ABOVE_MIDDLE,
        };
        let slope = self.bullet_slope(start, angle_degrees);
        for _ in 0..count {
            let damage = 5 * (u16::from(self.random.byte() % 3) + 1);
            let mut angle = angle_degrees;
            if !accurate {
                let first = f64::from(self.random.byte());
                let second = f64::from(self.random.byte());
                angle += (first - second) * SPREAD_STEP_DEGREES;
            }
            self.player_line_attack(player, start, angle, slope, damage);
        }
    }

    /// Takes the lines the player's attacks hit since the last call, for gun
    /// activation, in hit order.
    pub(crate) fn take_shot_lines(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.shot_lines)
    }

    /// Takes the lines monsters' attacks hit since the last call, for gun
    /// activation, in hit order.
    pub(crate) fn take_monster_shot_lines(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.monster_shot_lines)
    }

    /// The special lines a bullet's path crosses up to `reach`, the fraction
    /// of the path where the bullet stops, in crossing order.
    pub(super) fn shot_special_lines(
        &self,
        start: ActorTracePoint,
        end: ActorTracePoint,
        reach: f64,
    ) -> Vec<usize> {
        line_trace::line_crossings(self, start.position, end.position)
            .filter_map(|crossing| {
                let line = self.line(crossing.line)?;
                let fraction = line_trace::trace_fraction(
                    start.position,
                    end.position,
                    line.start,
                    line.end,
                )?;
                Some((crossing.line, fraction, line.special.is_special()))
            })
            .take_while(|&(_, fraction, _)| fraction <= reach)
            .filter_map(|(line, _, special)| special.then_some(line))
            .collect()
    }

    /// Classic `P_BulletSlope`: autoaims straight ahead, then to the left,
    /// then to the right. Level when no actor is in reach.
    fn bullet_slope(&self, start: ActorTracePoint, angle_degrees: f64) -> f64 {
        [0.0, AUTOAIM_TURN_DEGREES, -AUTOAIM_TURN_DEGREES]
            .into_iter()
            .find_map(|turn| self.aim_line(start, angle_degrees + turn))
            .unwrap_or(0.0)
    }

    /// Classic `P_AimLineAttack`: the slope to the middle of the visible
    /// part of the first shootable actor along `angle_degrees`.
    fn aim_line(
        &self,
        start: ActorTracePoint,
        angle_degrees: f64,
    ) -> Option<f64> {
        let end = point_at(start.position, angle_degrees, AUTOAIM_RANGE);
        let mut candidates: Vec<(f64, &RuntimeActor)> = self
            .actors()
            .filter(|actor| actor.is_shootable())
            .filter_map(|actor| {
                let (enter, _) = segment_circle_fractions(
                    start.position,
                    end,
                    actor.position,
                    actor.radius,
                )?;
                (enter > 0.0 && enter <= 1.0).then_some((enter, actor))
            })
            .collect();
        candidates.sort_unstable_by(|a, b| {
            a.0.total_cmp(&b.0).then(a.1.id.cmp(&b.1.id))
        });
        for (fraction, actor) in candidates {
            let distance = fraction * AUTOAIM_RANGE;
            let limit = MAX_AIM_SLOPE * distance;
            let hit_point = point_at(start.position, angle_degrees, distance);
            let (bottom, top) = self.slope_window(
                start.position,
                start.z,
                hit_point,
                (-limit, limit),
            )?;
            let actor_bottom = actor.feet_z - start.z;
            let actor_top = actor_bottom + actor.height;
            if actor_top < bottom || actor_bottom > top {
                continue;
            }
            return Some(
                (actor_bottom.max(bottom) + actor_top.min(top))
                    / 2.0
                    / distance,
            );
        }
        None
    }

    /// Classic `P_LineAttack` from the player: the bullet travels up to
    /// [`MISSILE_RANGE`] and damages the first shootable actor before a
    /// wall, leaving blood on the actor or a bullet puff on the wall. Every
    /// special line it reaches is queued for gun activation.
    fn player_line_attack(
        &mut self,
        player: SightBody,
        start: ActorTracePoint,
        angle_degrees: f64,
        slope: f64,
        damage: u16,
    ) {
        let end = ActorTracePoint {
            position: point_at(start.position, angle_degrees, MISSILE_RANGE),
            z: start.z + MISSILE_RANGE * slope,
        };
        let wall_hit = self.bullet_wall_hit(start, end);
        let wall = wall_hit.map_or(1.0, |wall| wall.fraction);
        let hit =
            trace_actors(self, start, end, None).into_iter().find(|hit| {
                hit.fraction <= wall
                    && self
                        .actor(hit.actor)
                        .is_some_and(RuntimeActor::is_shootable)
            });
        let reach = hit.map_or(wall, |hit| hit.fraction);
        let lines = self.shot_special_lines(start, end, reach);
        self.shot_lines.extend(lines);
        if let Some(hit) = hit {
            self.spawn_blood(start, end, hit.fraction, damage);
            self.damage_actor(hit.actor, damage, Some(player));
        } else if let Some(wall) = wall_hit {
            self.spawn_wall_puff(start, end, wall);
        }
    }
}

fn point_at(origin: MapPoint, angle_degrees: f64, distance: f64) -> MapPoint {
    let (sin, cos) = angle_degrees.to_radians().sin_cos();
    MapPoint { x: origin.x + distance * cos, y: origin.y + distance * sin }
}

#[cfg(test)]
mod tests;
