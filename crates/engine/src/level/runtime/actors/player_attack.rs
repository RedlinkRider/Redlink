//! The player's hitscan attacks, autoaim and BFG spray.

use super::super::{MapPoint, RuntimeLevel, SightBody};
use super::attack::{MAX_AIM_SLOPE, MISSILE_RANGE, SHOT_ABOVE_MIDDLE};
use super::{ActorId, ActorTarget, RuntimeActor};
use crate::level::line_trace;
use crate::player::{ActorTracePoint, segment_circle_fractions, trace_actors};
use crate::random::GameplayRandom;
use redlink_definitions::actors::ActorClass;

/// Reach of the player's autoaim. Source: `16*64*FRACUNIT` in
/// `P_BulletSlope`.
const AUTOAIM_RANGE: f64 = 1024.0;
/// Turn to either side that autoaim also tries: 2^26 of a 2^32 turn.
const AUTOAIM_TURN_DEGREES: f64 = 360.0 / 64.0;
/// Player bullet spread per unit of random difference: 2^18 of a 2^32 turn.
const SPREAD_STEP_DEGREES: f64 = 360.0 / 16384.0;
/// Tracers in a BFG spray, spread over a quarter turn. Source: `A_BFGSpray`.
const BFG_SPRAY_TRACERS: u8 = 40;
/// Damage rolls of 1 to 8 summed for each BFG spray tracer.
const BFG_SPRAY_ROLLS: u8 = 15;

/// Where autoaim points: the turned angle and the slope.
#[derive(Clone, Copy, Debug)]
pub(super) struct Aim {
    pub(super) angle: f64,
    pub(super) slope: f64,
}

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
        let start = player_shot_start(player);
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

    /// The level's gameplay random stream, for the player's weapon.
    pub(crate) const fn random_mut(&mut self) -> &mut GameplayRandom {
        &mut self.random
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

    /// Classic `P_BulletSlope`: the [`Self::autoaim`] slope, or level.
    fn bullet_slope(&self, start: ActorTracePoint, angle_degrees: f64) -> f64 {
        self.autoaim(start, angle_degrees).map_or(0.0, |aim| aim.slope)
    }

    /// Autoaims straight ahead, then to the left, then to the right.
    pub(super) fn autoaim(
        &self,
        start: ActorTracePoint,
        angle_degrees: f64,
    ) -> Option<Aim> {
        [0.0, AUTOAIM_TURN_DEGREES, -AUTOAIM_TURN_DEGREES].into_iter().find_map(
            |turn| {
                let angle = angle_degrees + turn;
                let (_, slope) = self.aim_line(start, angle)?;
                Some(Aim { angle, slope })
            },
        )
    }

    /// `BfgSpray`: 40 tracers from the player who fired BFG ball `id`,
    /// spread over a quarter turn centered on the ball's flight. Each
    /// autoaimed actor takes 15 to 120 damage and shows a BFG burst.
    pub(super) fn bfg_spray(&mut self, id: ActorId, player: Option<SightBody>) {
        let (Some(ball), Some(player)) = (self.actors.get(id), player) else {
            return;
        };
        if ball.shooter != Some(ActorTarget::Player) {
            return;
        }
        let start = player_shot_start(player);
        let first = f64::from(ball.angle_degrees) - 45.0;
        let step = 90.0 / f64::from(BFG_SPRAY_TRACERS);
        for tracer in 0..BFG_SPRAY_TRACERS {
            let angle = first + step * f64::from(tracer);
            let Some((target, _)) = self.aim_line(start, angle) else {
                continue;
            };
            let Some(actor) = self.actors.get(target) else { continue };
            let (position, z) =
                (actor.position, actor.feet_z + actor.height / 4.0);
            self.spawn_rising(ActorClass::BfgExtra, position, z, 0, 0.0, 0);
            let damage = (0..BFG_SPRAY_ROLLS)
                .map(|_| u16::from(self.random.byte() & 7) + 1)
                .sum();
            self.damage_actor(target, damage, Some(player));
        }
    }

    /// Classic `P_AimLineAttack`: the first shootable actor along
    /// `angle_degrees` and the slope to the middle of its visible part.
    fn aim_line(
        &self,
        start: ActorTracePoint,
        angle_degrees: f64,
    ) -> Option<(ActorId, f64)> {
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
            let slope = (actor_bottom.max(bottom) + actor_top.min(top))
                / 2.0
                / distance;
            return Some((actor.id, slope));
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

/// Where the player's attacks start: 8 units above the body's middle.
pub(super) fn player_shot_start(player: SightBody) -> ActorTracePoint {
    ActorTracePoint {
        position: player.position,
        z: player.feet_z + player.height / 2.0 + SHOT_ABOVE_MIDDLE,
    }
}

fn point_at(origin: MapPoint, angle_degrees: f64, distance: f64) -> MapPoint {
    let (sin, cos) = angle_degrees.to_radians().sin_cos();
    MapPoint { x: origin.x + distance * cos, y: origin.y + distance * sin }
}

#[cfg(test)]
mod tests;
