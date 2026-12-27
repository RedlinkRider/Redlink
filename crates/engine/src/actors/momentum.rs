//! Classic momentum of actors that are not missiles: thrust from damage,
//! sliding with friction, and gravity.

use super::attack::angle_between;
use super::bounce::{bouncer_gravity, floor_bounce};
use super::chase::FLOAT_SPEED;
use crate::level::{
    ActorId, Friction, MAX_STEP_HEIGHT, MapPoint, PlayerHit,
    PositionBlockReason, RuntimeActor, RuntimeLevel, SightBody, SoundOrigin,
    approx_distance, body_bounce, full_bounce, player_bounce, query_position,
};
use redlink_definitions::SoundEffect;
use redlink_definitions::actors::ActorFlags;

/// Fall per tic gravity adds. Source: `GRAVITY`.
const GRAVITY: f64 = 1.0;
/// Fastest horizontal momentum. Source: `MAXMOVE`.
const MAX_MOVE: f64 = 30.0;
/// Momentum below which friction stops an actor. Source: `STOPSPEED`.
const STOP_SPEED: f64 = 1.0 / 16.0;
/// Momentum per tic above which a corpse half off a step keeps sliding.
/// Source: `FRACUNIT/4` in `P_XYMovement`.
pub(crate) const CORPSE_SLIDE_SPEED: f64 = 0.25;
/// Thrust per point of damage against a mass of 1. Source: `FRACUNIT>>3`
/// times 100 in `P_DamageMobj`.
const THRUST_PER_DAMAGE: f64 = 12.5;
/// The player's mass. Source: `mass` of `MT_PLAYER`.
pub(super) const PLAYER_MASS: i32 = 100;
/// Height above the inflictor from which a killing hit may throw the
/// target toward it.
const FALL_FORWARD_HEIGHT: f64 = 64.0;
/// How many heights the original can tell apart, in map units. Source:
/// `fixed_t`, which counts from -32768 up to 32768.
const HEIGHT_RANGE: f64 = 65536.0;

impl RuntimeLevel {
    /// The thrust of classic `P_DamageMobj` on an actor, away from
    /// `attacker`. See [`Self::thrust`].
    pub(super) fn thrust_actor(
        &mut self,
        id: ActorId,
        amount: u16,
        attacker: SightBody,
    ) {
        let Some(actor) = self.actor(id) else { return };
        let Some(state) = actor.state else { return };
        let mass = state.definition().mass;
        let push = self.thrust(
            actor.sight_body(),
            actor.health,
            mass,
            amount,
            attacker,
        );
        if let Some(actor) = self.actor_mut(id) {
            actor.momentum[0] += push[0];
            actor.momentum[1] += push[1];
        }
    }

    /// The thrust of a monster's `hit` on the player, whose mass is 100, in
    /// map units per tic. See [`Self::thrust`].
    pub(crate) fn player_thrust(
        &mut self,
        hit: PlayerHit,
        player: SightBody,
        health: u16,
    ) -> [f64; 2] {
        let health = i32::from(health);
        self.thrust(player, health, PLAYER_MASS, hit.damage, hit.inflictor)
    }

    /// The thrust of classic `P_DamageMobj`: a push away from `inflictor` of
    /// `amount` over `mass`. A hit of under 40 that kills a target standing
    /// more than 64 units above the inflictor throws it toward the
    /// inflictor four times as hard, on half of such hits.
    fn thrust(
        &mut self,
        target: SightBody,
        health: i32,
        mass: i32,
        amount: u16,
        inflictor: SightBody,
    ) -> [f64; 2] {
        let mut angle = angle_between(inflictor.position, target.position);
        let mut thrust =
            f64::from(amount) * THRUST_PER_DAMAGE / f64::from(mass.max(1));
        let falls_forward = amount < 40
            && i32::from(amount) > health
            && target.feet_z - inflictor.feet_z > FALL_FORWARD_HEIGHT;
        if falls_forward && self.random_mut().byte() & 1 != 0 {
            angle += 180.0;
            thrust *= 4.0;
        }
        let (sin, cos) = angle.to_radians().sin_cos();
        [thrust * cos, thrust * sin]
    }

    /// Classic `P_XYMovement` for an actor that is not a missile: it moves
    /// by its horizontal momentum, at most 30 units per tic, in steps of at
    /// most 15 units in the positive directions, as the original splits
    /// them (see [`next_move_step`]). A blocked step stops it, as does a ledge
    /// under classic rules, unless it is a corpse. On the floor, friction
    /// slows it, except a corpse still sliding off a step.
    pub(super) fn move_horizontally(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) {
        let Some(actor) = self.actor_mut(id) else { return };
        let [x, y, _] = &mut actor.momentum;
        *x = x.clamp(-MAX_MOVE, MAX_MOVE);
        *y = y.clamp(-MAX_MOVE, MAX_MOVE);
        // An item or a decoration has no health either, but no states.
        let corpse = actor.health == 0 && actor.state.is_some();
        let mut flags = actor.flags();
        flags.dropoff |= self.profile().momentum_crosses_ledges();
        let Some(floor) = self.step_by_momentum(id, flags, player) else {
            return;
        };
        let landed =
            |actor: &&RuntimeActor| wrapped_height(actor.feet_z) <= floor;
        let Some(actor) = self.actor(id).filter(landed) else {
            return;
        };
        let [x, y, _] = actor.momentum;
        // QUIRK: a corpse half off a step slides on without friction, as in
        // `P_XYMovement`, and so does what bounces. Switched by
        // `corpses_slide_off_steps`.
        let sliding_off_step = (corpse || flags.bounces)
            && self.profile().flags.corpses_slide_off_steps
            && (x.abs() > CORPSE_SLIDE_SPEED || y.abs() > CORPSE_SLIDE_SPEED)
            && self
                .sector_at(actor.position())
                .is_some_and(|sector| sector.floor_height != floor);
        if sliding_off_step {
            return;
        }
        let kept = self.friction_of(actor).kept();
        let Some(actor) = self.actor_mut(id) else { return };
        if x.abs() < STOP_SPEED && y.abs() < STOP_SPEED {
            actor.momentum[0] = 0.0;
            actor.momentum[1] = 0.0;
        } else {
            actor.momentum[0] *= kept;
            actor.momentum[1] *= kept;
        }
    }

    /// The friction of the floor `actor` stands on. Source: `P_GetFriction`.
    pub(super) fn friction_of(&self, actor: &RuntimeActor) -> Friction {
        let flags = actor.flags();
        if flags.no_gravity || flags.no_clip {
            return Friction::NORMAL;
        }
        self.friction_under(actor.body_at(actor.position()))
    }

    /// Moves actor `id` by its horizontal momentum in the original's steps.
    /// Returns the floor at the end, or `None` when a step was blocked, which
    /// stops the actor, or when there was no move. A teleport ends the move,
    /// and so does a bounce off a wall.
    fn step_by_momentum(
        &mut self,
        id: ActorId,
        flags: ActorFlags,
        player: Option<SightBody>,
    ) -> Option<f64> {
        let [mut dx, mut dy, _] = self.actor(id)?.momentum;
        let mut floor = None;
        let positive_only = self.profile().flags.positive_moves_split_only;
        while dx != 0.0 || dy != 0.0 {
            let (step_x, step_y) =
                next_move_step(&mut dx, &mut dy, positive_only);
            let actor = self.actor(id)?;
            let destination = MapPoint {
                x: actor.position().x + step_x,
                y: actor.position().y + step_y,
            };
            self.touch_by_actor(id, destination, player);
            let actor = self.actor(id)?;
            let (from, feet_z) = (actor.position(), actor.feet_z);
            let doll = actor.is_voodoo_doll();
            let mut accepted = self
                .try_move(actor, destination, flags, player)
                .map(|floor_z| (destination, floor_z))
                .ok();
            if accepted.is_none()
                && let Some([x, y]) = self.bounce_off_wall(actor, destination)
            {
                if doll {
                    let origin = SoundOrigin::Actor(id);
                    self.emit_positioned_sound(
                        origin,
                        SoundEffect::Grunt,
                        from,
                    );
                }
                let actor = self.actor_mut(id)?;
                (actor.momentum[0], actor.momentum[1]) = (x, y);
                return floor.or(Some(feet_z));
            }
            if accepted.is_none() && doll {
                accepted = self.doll_slide(actor, destination, flags, player);
                let reached = accepted.map(|(reached, _)| reached);
                let [stops_x, stops_y] =
                    self.wall_stops_doll(actor, destination, reached);
                if accepted.is_none() && !(stops_x && stops_y) {
                    accepted = query_position(self, actor.body_at(from))
                        .map(|here| (from, here.geometry.floor_z));
                }
                if let Some(doll) = self.actor_mut(id) {
                    if stops_x {
                        (dx, doll.momentum[0]) = (0.0, 0.0);
                    }
                    if stops_y {
                        (dy, doll.momentum[1]) = (0.0, 0.0);
                    }
                }
            }
            let Some((destination, floor_z)) = accepted else {
                if let Some(actor) = self.actor_mut(id) {
                    actor.momentum[0] = 0.0;
                    actor.momentum[1] = 0.0;
                }
                return None;
            };
            self.set_actor_pose(id, destination, feet_z);
            if self.cross_special_lines(id, from, player) {
                return self
                    .sector_at(self.actor(id)?.position())
                    .map(|sector| sector.floor_height);
            }
            floor = Some(floor_z);
        }
        floor
    }

    /// What is left of the momentum of an actor after it hits a wall on its
    /// way to `destination`, or `None` if it does not bounce. All do on ice,
    /// a voodoo doll like the player. Source: `P_XYMovement` in MBF.
    fn bounce_off_wall(
        &self,
        actor: &RuntimeActor,
        destination: MapPoint,
    ) -> Option<[f64; 2]> {
        let flags = actor.flags();
        if !flags.bounces && !self.friction_of(actor).is_ice() {
            return None;
        }
        let line = self.line(self.wall_struck(actor, destination)?)?;
        let along = [line.end.x - line.start.x, line.end.y - line.start.y];
        let [x, y, _] = actor.momentum;
        if actor.is_voodoo_doll() {
            player_bounce([x, y], along)
        } else if flags.bounces && flags.no_gravity {
            Some(full_bounce([x, y], along))
        } else {
            Some(body_bounce([x, y], along))
        }
    }

    /// The wall that keeps `actor` out of `destination`: a one-sided line, a
    /// step too high or an opening too low. A line that only has a blocking
    /// flag is none. Source: `blockline` in `PIT_CheckLine`.
    fn wall_struck(
        &self,
        actor: &RuntimeActor,
        destination: MapPoint,
    ) -> Option<usize> {
        let check = query_position(self, actor.body_at(destination))?.geometry;
        let feet_z = actor.feet_z.max(check.floor_z);
        if check.blocking_line.is_some() {
            let flagged = PositionBlockReason::ExplicitlyBlocking;
            let wall = check.blocking_reason != Some(flagged);
            check.blocking_line.filter(|_| wall)
        } else if check.floor_z - actor.feet_z > MAX_STEP_HEIGHT {
            check.floor_constraint_line
        } else if check.ceiling_z - feet_z < actor.height {
            check.ceiling_constraint_line
        } else {
            None
        }
    }

    /// Where a voodoo doll ends up when its move to `destination` is blocked,
    /// and the floor there: along y alone, or else along x alone. Source: the
    /// `stairstep` of `P_SlideMove`, which a player's body runs in place of
    /// stopping. The traces along slanted walls are left out.
    fn doll_slide(
        &self,
        doll: &RuntimeActor,
        destination: MapPoint,
        flags: ActorFlags,
        player: Option<SightBody>,
    ) -> Option<(MapPoint, f64)> {
        let from = doll.position();
        [
            MapPoint { x: from.x, y: destination.y },
            MapPoint { x: destination.x, y: from.y },
        ]
        .into_iter()
        .filter(|&to| to != from)
        .find_map(|to| {
            let floor = self.try_move(doll, to, flags, player).ok()?;
            Some((to, floor))
        })
    }

    /// Along which axes, x and y, a wall takes the momentum of a voodoo doll
    /// whose move to `destination` was blocked and which slid to `reached`,
    /// if anywhere. A body in the way takes none: the doll goes on pushing.
    /// Source: `P_SlideMove`, where only `P_HitSlideLine` changes momentum.
    fn wall_stops_doll(
        &self,
        doll: &RuntimeActor,
        destination: MapPoint,
        reached: Option<MapPoint>,
    ) -> [bool; 2] {
        let from = doll.position();
        let struck = |to| self.wall_struck(doll, to).is_some();
        if !struck(destination) {
            return [false, false];
        }
        if let Some(reached) = reached {
            let along_y = reached.x == from.x;
            return [along_y, !along_y];
        }
        let stops_x = struck(MapPoint { x: destination.x, y: from.y });
        let stops_y = struck(MapPoint { x: from.x, y: destination.y });
        // A corner stops both, though neither axis alone meets it.
        if stops_x || stops_y { [stops_x, stops_y] } else { [true, true] }
    }

    /// Classic `P_ZMovement` for an actor that is not a missile: it moves by
    /// its vertical momentum and stops at the highest floor and the lowest
    /// ceiling its radius reaches. Above that floor, gravity pulls it down
    /// unless it has `NOGRAVITY`. A floating monster also rises or sinks 4
    /// units toward a target it is close to.
    pub(super) fn move_vertically(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) {
        let Some(actor) = self.actor(id) else { return };
        let Some(query) = query_position(self, actor.body_at(actor.position()))
        else {
            return;
        };
        let flags = actor.flags();
        let (floor, ceiling) = self
            .vertical_bounds(actor, flags)
            .unwrap_or((query.geometry.floor_z, query.geometry.ceiling_z));
        let before = actor.momentum[2];
        let mut rise = before;
        let mass = actor.state.map_or(0, |state| state.definition().mass);
        let bouncing = flags.bounces && before != 0.0;
        let mut feet_z = actor.feet_z + rise;
        if flags.float && !actor.skull_fly && !actor.in_float {
            feet_z += self.float_toward_target(actor, feet_z, player);
        }
        // QUIRK: under a floor at -32768 there is no lower height, so a body
        // that falls to it never lands and slides without friction, as in
        // `P_ZMovement`. Voodoo dolls work as timers there.
        if wrapped_height(feet_z) <= floor {
            feet_z = floor;
            rise = if bouncing && before < 0.0 {
                floor_bounce(flags, mass, before)
            } else {
                rise.max(0.0)
            };
        } else if !flags.no_gravity {
            rise = if bouncing {
                bouncer_gravity(mass, rise)
            } else {
                after_gravity(rise)
            };
        }
        if wrapped_height(feet_z + actor.height) > ceiling {
            rise = if bouncing { -before.abs() } else { rise.min(0.0) };
            feet_z = (ceiling - actor.height).max(floor);
        }
        let position = actor.position();
        self.set_actor_pose(id, position, feet_z);
        if let Some(actor) = self.actor_mut(id) {
            actor.momentum[2] = rise;
            actor.grounded |= feet_z == floor && rise == 0.0;
        }
        if flags.touchy && feet_z == floor && before < 0.0 {
            self.burst_on_floor(id, player);
        }
    }

    /// The floor and ceiling of an effect, which uses those under its middle
    /// as `P_SpawnMobj` sets them; `None` for any other actor, which uses
    /// those its radius reaches. A lookup where a shot grazed a wall may find
    /// the far side.
    fn vertical_bounds(
        &self,
        actor: &RuntimeActor,
        flags: ActorFlags,
    ) -> Option<(f64, f64)> {
        let lookup = || self.point_sector(actor.position()).ok();
        let sector = flags
            .no_blockmap
            .then(|| actor.shot_sector.or_else(lookup))
            .flatten()
            .and_then(|sector| self.sector(sector))?;
        Some((sector.floor_height, sector.ceiling_height))
    }

    /// The rise of classic `P_ZMovement` for a floating monster at `feet_z`:
    /// 4 units toward its target when the target is more than a third as
    /// far above or below as it is away. The original measures from the
    /// target's feet plus half the floater's own height.
    fn float_toward_target(
        &self,
        actor: &RuntimeActor,
        feet_z: f64,
        player: Option<SightBody>,
    ) -> f64 {
        let Some(target) = self.target_body(actor.id(), player) else {
            return 0.0;
        };
        let distance = approx_distance(
            actor.position().x - target.position.x,
            actor.position().y - target.position.y,
        );
        let delta = target.feet_z + actor.height / 2.0 - feet_z;
        if delta < 0.0 && distance < -delta * 3.0 {
            -FLOAT_SPEED
        } else if delta > 0.0 && distance < delta * 3.0 {
            FLOAT_SPEED
        } else {
            0.0
        }
    }
}

/// The vertical momentum `rise` after a tic of gravity in the air. A fall
/// starts twice as fast. Source: `P_ZMovement`.
pub(super) fn after_gravity(rise: f64) -> f64 {
    if rise == 0.0 { -2.0 * GRAVITY } else { rise - GRAVITY }
}

/// `height` as the original's `fixed_t` holds it, which goes on at the other
/// end of its range past either end.
fn wrapped_height(height: f64) -> f64 {
    let half = HEIGHT_RANGE / 2.0;
    if (-half..half).contains(&height) {
        height
    } else {
        (height + half).rem_euclid(HEIGHT_RANGE) - half
    }
}

/// Takes the next step of a horizontal move with `dx`, `dy` left: half of
/// it while either exceeds 15 units, otherwise all of it. With
/// `positive_only`, as in the original, only positive moves are split.
pub(super) fn next_move_step(
    dx: &mut f64,
    dy: &mut f64,
    positive_only: bool,
) -> (f64, f64) {
    // QUIRK: only positive moves are split, as in `P_XYMovement`. Switched
    // by `positive_moves_split_only`.
    let split = |delta: f64| {
        let delta = if positive_only { delta } else { delta.abs() };
        delta > MAX_MOVE / 2.0
    };
    if split(*dx) || split(*dy) {
        *dx /= 2.0;
        *dy /= 2.0;
        (*dx, *dy)
    } else {
        let step = (*dx, *dy);
        (*dx, *dy) = (0.0, 0.0);
        step
    }
}

#[cfg(test)]
mod tests;
