//! The player's hitscan attacks, autoaim and BFG spray.

use super::super::{MapPoint, RuntimeLevel, SightBody};
use super::actions::MELEE_RANGE;
use super::attack::{
    MAX_AIM_SLOPE, MISSILE_RANGE, SHOT_ABOVE_MIDDLE, angle_between,
};
use super::{ActorId, ActorTarget, RuntimeActor};
use crate::level::line_trace;
use crate::player::{ActorTracePoint, segment_box_fractions, trace_actors};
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
/// Pellets in one super shotgun blast. Source: `A_FireShotgun2`.
const SUPER_SHOTGUN_PELLETS: u8 = 20;
/// Super shotgun slope spread per unit of random difference: 2^5 of a
/// 2^16 slope.
const SUPER_SHOTGUN_TILT_STEP: f64 = 1.0 / 2048.0;
/// Reach of the chainsaw, one past melee range so its puff starts at the
/// first frame. Source: `MELEERANGE+1` in `A_Saw`.
const SAW_RANGE: f64 = 65.0;
/// The bullet puff state a punch's puff starts at, past the bright frames.
/// Source: `S_PUFF3` in `P_SpawnPuff`.
const PUNCH_PUFF_INDEX: u8 = 2;
/// Damage a punch multiplies by with berserk. Source: `A_Punch`.
const BERSERK_MULTIPLIER: u16 = 10;
/// How far the chainsaw turns the player toward what it cuts, and how
/// close to it the player ends up: 1/20 and 1/21 of a quarter turn.
const SAW_TURN_DEGREES: f64 = 90.0 / 20.0;
const SAW_TURN_SETTLE_DEGREES: f64 = 90.0 / 21.0;

/// Where autoaim points: the turned angle and the slope.
#[derive(Clone, Copy, Debug)]
pub(super) struct Aim {
    pub(super) angle: f64,
    pub(super) slope: f64,
}

impl RuntimeLevel {
    /// `count` bullets as classic `P_BulletSlope` and `P_GunShot` fire
    /// them: autoaimed once, 5 to 15 damage each, and spread unless
    /// `accurate`. `(angle_degrees, view_slope)` is where the player looks.
    pub(crate) fn fire_player_bullets(
        &mut self,
        player: SightBody,
        (angle_degrees, view_slope): (f64, f64),
        count: u8,
        accurate: bool,
    ) {
        let start = player_shot_start(player);
        let slope = self.bullet_slope(start, angle_degrees, view_slope);
        for _ in 0..count {
            let damage = 5 * (u16::from(self.random.byte() % 3) + 1);
            let mut angle = angle_degrees;
            if !accurate {
                angle += self.random_difference() * SPREAD_STEP_DEGREES;
            }
            let end = shot_end(start, angle, slope, MISSILE_RANGE);
            self.player_line_attack(player, start, end, damage, 0, true);
        }
    }

    /// Classic `A_FireShotgun2`: 20 pellets of 5 to 15 damage along the
    /// autoaimed slope, spread twice as wide as other guns and up and down.
    pub(crate) fn fire_super_shotgun(
        &mut self,
        player: SightBody,
        (angle_degrees, view_slope): (f64, f64),
    ) {
        let start = player_shot_start(player);
        let slope = self.bullet_slope(start, angle_degrees, view_slope);
        for _ in 0..SUPER_SHOTGUN_PELLETS {
            let damage = 5 * (u16::from(self.random.byte() % 3) + 1);
            let turn = self.random_difference() * 2.0 * SPREAD_STEP_DEGREES;
            let tilt = self.random_difference() * SUPER_SHOTGUN_TILT_STEP;
            let end = shot_end(
                start,
                angle_degrees + turn,
                slope + tilt,
                MISSILE_RANGE,
            );
            self.player_line_attack(player, start, end, damage, 0, true);
        }
    }

    /// Classic `A_Punch`: a punch of 2 to 20 damage, or ten times that
    /// with `berserk`, within melee range, slightly off `angle_degrees`.
    /// When it finds an actor, returns the angle the player turns to, facing
    /// it.
    pub(crate) fn player_punch(
        &mut self,
        player: SightBody,
        angle_degrees: f64,
        berserk: bool,
    ) -> Option<f64> {
        let mut damage = 2 * (u16::from(self.random.byte() % 10) + 1);
        if berserk {
            damage *= BERSERK_MULTIPLIER;
        }
        let angle =
            angle_degrees + self.random_difference() * SPREAD_STEP_DEGREES;
        let start = player_shot_start(player);
        let aim = self.aim_line(start, angle, MELEE_RANGE);
        let slope = aim.map_or(0.0, |(_, slope)| slope);
        let end = shot_end(start, angle, slope, MELEE_RANGE);
        self.player_line_attack(
            player,
            start,
            end,
            damage,
            PUNCH_PUFF_INDEX,
            true,
        );
        let target = self.actors.get(aim?.0)?.position;
        Some(angle_between(player.position, target))
    }

    /// Classic `A_Saw`: a cut of 2 to 20 damage within 65 units, slightly
    /// off `angle_degrees`. When it finds an actor, returns the angle the
    /// player turns to, pulled toward it.
    pub(crate) fn player_saw(
        &mut self,
        player: SightBody,
        angle_degrees: f64,
    ) -> Option<f64> {
        let damage = 2 * (u16::from(self.random.byte() % 10) + 1);
        let angle =
            angle_degrees + self.random_difference() * SPREAD_STEP_DEGREES;
        let start = player_shot_start(player);
        let aim = self.aim_line(start, angle, SAW_RANGE);
        let slope = aim.map_or(0.0, |(_, slope)| slope);
        let end = shot_end(start, angle, slope, SAW_RANGE);
        self.player_line_attack(player, start, end, damage, 0, false);
        let target = self.actors.get(aim?.0)?.position;
        let toward = angle_between(player.position, target);
        Some(saw_turn(angle_degrees, toward))
    }

    /// The difference of two random bytes, as classic spread uses.
    fn random_difference(&mut self) -> f64 {
        let first = f64::from(self.random.byte());
        let second = f64::from(self.random.byte());
        first - second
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

    /// Classic `P_BulletSlope`: the [`Self::autoaim`] slope, or the
    /// view's, which is level in the original.
    fn bullet_slope(
        &self,
        start: ActorTracePoint,
        angle_degrees: f64,
        view_slope: f64,
    ) -> f64 {
        self.autoaim(start, angle_degrees).map_or(view_slope, |aim| aim.slope)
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
                let (_, slope) = self.aim_line(start, angle, AUTOAIM_RANGE)?;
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
            let Some((target, _)) = self.aim_line(start, angle, AUTOAIM_RANGE)
            else {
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

    /// Classic `P_AimLineAttack`: the first shootable actor within `range`
    /// along `angle_degrees` and the slope to the middle of its visible
    /// part.
    fn aim_line(
        &self,
        start: ActorTracePoint,
        angle_degrees: f64,
        range: f64,
    ) -> Option<(ActorId, f64)> {
        let end = point_at(start.position, angle_degrees, range);
        let blocks = self.shot_blocks(start.position, end);
        let mut candidates: Vec<(f64, &RuntimeActor)> = self
            .shot_actors(&blocks, start.position, end)
            .filter(|actor| actor.is_shootable())
            .filter_map(|actor| {
                let (enter, _) = segment_box_fractions(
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
            let distance = fraction * range;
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

    /// Classic `P_LineAttack` from the player: the bullet travels from
    /// `start` to `end` and damages the first shootable actor before a
    /// wall, leaving blood on an actor that bleeds or a bullet puff from state
    /// `puff_index` on the wall. Every
    /// special line it reaches is queued for gun activation.
    fn player_line_attack(
        &mut self,
        player: SightBody,
        start: ActorTracePoint,
        end: ActorTracePoint,
        damage: u16,
        puff_index: u8,
        thrusts: bool,
    ) {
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
            self.spawn_hit_effect(
                hit.actor,
                start,
                end,
                hit.fraction,
                damage,
                puff_index,
            );
            if thrusts {
                self.damage_actor(hit.actor, damage, Some(player));
            } else {
                self.damage_actor_unpushed(hit.actor, damage, player);
            }
        } else if let Some(wall) = wall_hit {
            self.spawn_wall_puff(start, end, wall, puff_index);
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

/// Where a shot from `start` along `angle_degrees` and `slope` ends after
/// `range`.
fn shot_end(
    start: ActorTracePoint,
    angle_degrees: f64,
    slope: f64,
    range: f64,
) -> ActorTracePoint {
    ActorTracePoint {
        position: point_at(start.position, angle_degrees, range),
        z: start.z + range * slope,
    }
}

/// The angle the chainsaw leaves a player facing `facing` who cut
/// something at `toward`: a small turn toward it, or else just short of it.
fn saw_turn(facing: f64, toward: f64) -> f64 {
    let delta = (toward - facing).rem_euclid(360.0);
    let turned = if delta > 180.0 {
        if delta - 360.0 < -SAW_TURN_DEGREES {
            toward + SAW_TURN_SETTLE_DEGREES
        } else {
            facing - SAW_TURN_DEGREES
        }
    } else if delta > SAW_TURN_DEGREES {
        toward - SAW_TURN_SETTLE_DEGREES
    } else {
        facing + SAW_TURN_DEGREES
    };
    turned.rem_euclid(360.0)
}

fn point_at(origin: MapPoint, angle_degrees: f64, distance: f64) -> MapPoint {
    let (sin, cos) = angle_degrees.to_radians().sin_cos();
    MapPoint { x: origin.x + distance * cos, y: origin.y + distance * sin }
}

#[cfg(test)]
mod tests;
