//! The classic `Chase` action function and monster walking.

use super::actions::class_sound;
use crate::level::{
    ActorId, BLOCKING_LINE, Friction, MAX_STEP_HEIGHT, MapPoint, MoveDirection,
    PLAYER_RADIUS, RuntimeActor, RuntimeLevel, RuntimeLine, SightBody,
    approx_distance, overlapping_solid_thing, query_position,
};
use crate::specials::{LineActivator, Trigger};
use redlink_definitions::SoundId;
use redlink_definitions::actors::{ActorFlags, StateLabel};

/// Distance along an axis within which `Chase` does not walk along it.
const AXIS_DEAD_ZONE: f64 = 10.0;
/// The share of a step on ice that a walking monster adds to its momentum.
/// Source: `P_Move` in MBF.
const ICE_PUSH: f64 = 0.25;
/// How far a floating monster rises or sinks per tic. Source: `FLOATSPEED`.
pub(super) const FLOAT_SPEED: f64 = 4.0;
/// The random byte from which a monster at a door does what it seldom does.
/// Source: `P_Move` in MBF.
const OTHER_CHOICE_ROLL: u8 = 230;

impl RuntimeLevel {
    /// `Chase`: counts down the reaction time and threshold, turns toward the move
    /// direction and attacks or walks toward the target. Without a live
    /// target the actor looks all around, then returns to its `Spawn` state.
    /// After a missile attack it moves before it may attack again.
    pub(super) fn chase(&mut self, id: ActorId, player: Option<SightBody>) {
        let fast = self.fast_monsters();
        let target = self.target_body(id, player);
        let Some(actor) = self.actor_mut(id) else { return };
        actor.reaction_time = (actor.reaction_time - 1).max(0);
        actor.threshold = match target {
            Some(_) => actor.threshold.saturating_sub(1),
            None => 0,
        };
        let backing = actor.backing > 0;
        if !backing && let Some(direction) = actor.move_direction {
            actor.angle_degrees = turn_toward(actor.angle_degrees, direction);
        }
        if backing {
            self.face_target(id, player);
        }
        let Some(target) = target else {
            if !self.look_for_target(id, player, true) {
                self.enter_label(id, StateLabel::Spawn, player);
            }
            return;
        };
        let Some(actor) = self.actor_mut(id) else { return };
        if std::mem::take(&mut actor.just_attacked) {
            if !fast {
                self.new_chase_direction(id, target.position, player);
            }
            return;
        }
        if self.chase_attack(id, target, player)
            || self.changes_target(id, target, player)
        {
            return;
        }
        let Some(actor) = self.actor_mut(id) else { return };
        actor.backing = actor.backing.saturating_sub(1);
        actor.move_count = actor.move_count.saturating_sub(1);
        if actor.move_count < 0 || !self.careful_step(id, player) {
            self.new_chase_direction(id, target.position, player);
        }
        let game = self.definitions();
        let sound =
            self.actor(id).and_then(|actor| actor.state).is_some_and(|state| {
                game.actor(state.class()).sounds.active != SoundId::default()
            });
        if sound
            && (self.level_tics() as u64)
                .wrapping_mul(0x9E37_79B9)
                .wrapping_add(id.sound_origin_key())
                .to_le_bytes()[3]
                < 3
        {
            self.actor_sound(
                id,
                class_sound(self.definitions(), |sounds| sounds.active),
            );
        }
    }

    /// The attack choice of classic `A_Chase`: a melee attack in melee
    /// range, otherwise a missile attack once the move count has run out
    /// (at any time with fast monsters) and `P_CheckMissileRange` agrees.
    fn chase_attack(
        &mut self,
        id: ActorId,
        target: SightBody,
        player: Option<SightBody>,
    ) -> bool {
        let Some(actor) = self.actor(id) else { return false };
        let Some(state) = actor.state else { return false };
        if state.has(StateLabel::Melee) && self.in_melee_range(actor, target) {
            self.actor_sound(
                id,
                class_sound(self.definitions(), |sounds| sounds.attack),
            );
            self.enter_label(id, StateLabel::Melee, player);
            self.remember_bite(id);
            return true;
        }
        let may_fire = state.has(StateLabel::Missile)
            && (self.fast_monsters() || actor.move_count == 0);
        if !may_fire || !self.decides_missile_attack(id, target, player) {
            return false;
        }
        self.enter_label(id, StateLabel::Missile, player);
        if let Some(actor) = self.actor_mut(id) {
            actor.just_attacked = true;
        }
        true
    }

    /// Picks a direction toward `target`, or away from a ledge, a friend or an
    /// enemy that only fights with its hands.
    /// Source: `P_NewChaseDir` in MBF.
    fn new_chase_direction(
        &mut self,
        id: ActorId,
        target: MapPoint,
        player: Option<SightBody>,
    ) {
        if let Some(actor) = self.actor_mut(id) {
            actor.backing = 0;
        }
        if let Some(back) = self.away_from_ledge(id) {
            self.choose_direction(id, back, player);
            // Small steps are enough.
            if let Some(actor) = self.actor_mut(id) {
                actor.move_count = 1;
            }
            return;
        }
        let target = self.friend_keeps_distance(id, target);
        let Some(actor) = self.actor(id) else { return };
        let from = actor.position();
        let [dx, dy] = [target.x - from.x, target.y - from.y];
        if !self.backs_away(id, approx_distance(dx, dy)) {
            self.choose_direction(id, [dx, dy], player);
            return;
        }
        let steps = self.random_mut().byte() & 15;
        self.choose_direction(id, [-dx, -dy], player);
        if steps > 0
            && let Some(actor) = self.actor_mut(id)
        {
            actor.backing = steps;
            actor.move_count = i16::from(steps);
        }
    }

    /// Classic `P_NewChaseDir`: picks a direction toward `dx`, `dy`, trying the
    /// diagonal, then each axis, the old direction and finally every other
    /// direction, avoiding turning around until last.
    fn choose_direction(
        &mut self,
        id: ActorId,
        [dx, dy]: [f64; 2],
        player: Option<SightBody>,
    ) {
        let Some(actor) = self.actor(id) else { return };
        let old = actor.move_direction;
        let turnaround = old.map(MoveDirection::opposite);
        let east_west =
            if dx > 0.0 { MoveDirection::East } else { MoveDirection::West };
        let north_south =
            if dy < 0.0 { MoveDirection::South } else { MoveDirection::North };
        let mut along_x = (dx.abs() > AXIS_DEAD_ZONE).then_some(east_west);
        let mut along_y = (dy.abs() > AXIS_DEAD_ZONE).then_some(north_south);
        if along_x.is_some() && along_y.is_some() {
            let diagonal = diagonal_toward(dx, dy);
            if Some(diagonal) != turnaround
                && self.try_walk(id, diagonal, player)
            {
                return;
            }
        }
        if self.random_mut().byte() > 200 || dy.abs() > dx.abs() {
            std::mem::swap(&mut along_x, &mut along_y);
        }
        for direction in [along_x, along_y].into_iter().flatten() {
            if Some(direction) != turnaround
                && self.try_walk(id, direction, player)
            {
                return;
            }
        }
        if let Some(old) = old
            && self.try_walk(id, old, player)
        {
            return;
        }
        if self.try_every_direction(id, turnaround, player) {
            return;
        }
        if let Some(turnaround) = turnaround
            && self.try_walk(id, turnaround, player)
        {
            return;
        }
        if let Some(actor) = self.actor_mut(id) {
            actor.move_direction = None;
        }
    }

    /// Tries all eight directions but `turnaround`, from a random end of the
    /// compass. Returns whether one led somewhere.
    fn try_every_direction(
        &mut self,
        id: ActorId,
        turnaround: Option<MoveDirection>,
        player: Option<SightBody>,
    ) -> bool {
        let clockwise = self.random_mut().byte() & 1 == 0;
        (0..8).any(|index| {
            let direction = MoveDirection::from_index(if clockwise {
                7 - index
            } else {
                index
            });
            Some(direction) != turnaround
                && self.try_walk(id, direction, player)
        })
    }

    /// Classic `P_TryWalk`: walks one step in `direction` and, on success,
    /// keeps that direction for up to 15 more steps.
    fn try_walk(
        &mut self,
        id: ActorId,
        direction: MoveDirection,
        player: Option<SightBody>,
    ) -> bool {
        if let Some(actor) = self.actor_mut(id) {
            actor.move_direction = Some(direction);
        }
        if !self.careful_step(id, player) {
            return false;
        }
        let count = self.random_mut().byte() & 15;
        if let Some(actor) = self.actor_mut(id) {
            actor.move_count = i16::from(count);
        }
        true
    }

    /// Classic `P_Move`: one step of the actor's speed in its move
    /// direction. Walking actors stand on the floor they reach. A floating
    /// actor that only lacks the height to move rises or sinks 4 units
    /// instead. A step blocked by lines the actor uses stops the actor and
    /// counts as a successful move; the doors among them are queued for the
    /// sector movers to open. In mud the step is shorter. On ice the actor
    /// pushes off instead, and its momentum carries it.
    pub(super) fn move_actor(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) -> bool {
        let Some(actor) = self.actor(id) else { return false };
        let (Some(direction), Some(state)) =
            (actor.move_direction, actor.state)
        else {
            return false;
        };
        let definition = state.definition();
        let flags = actor.flags();
        let [momentum_x, momentum_y, _] = actor.momentum;
        let momentum = [momentum_x, momentum_y];
        let friction = if self.profile().friction_works_on_monsters() {
            self.friction_of(actor)
        } else {
            Friction::NORMAL
        };
        let usual = definition.walking_speed(self.fast_monsters());
        let speed = friction.walking_step(usual, momentum);
        let (step_x, step_y) = direction.step();
        let destination = MapPoint {
            x: actor.position().x + speed * step_x,
            y: actor.position().y + speed * step_y,
        };
        self.touch_by_actor(id, destination, player);
        let Some(actor) = self.actor(id) else { return false };
        let from = actor.position();
        let mut step = self.try_move(actor, destination, flags, player);
        let jumps =
            step.is_err() && self.jumps_to_friend(id, destination, player);
        let Some(actor) = self.actor(id) else { return false };
        if jumps {
            let flags = ActorFlags { dropoff: true, ..flags };
            step = self.try_move(actor, destination, flags, player);
        }
        match step {
            Ok(_) if friction.is_ice() => {
                let push = speed * ICE_PUSH * friction.thrust(momentum);
                let Some(actor) = self.actor_mut(id) else { return false };
                actor.momentum[0] += push * step_x;
                actor.momentum[1] += push * step_y;
                actor.in_float = false;
                true
            }
            Ok(floor_z) => {
                let stays_up = flags.float || self.falls_free(actor, floor_z);
                let feet_z = if stays_up { actor.feet_z } else { floor_z };
                self.step_to(id, (from, destination), feet_z, player)
            }
            Err(blocked) => self.blocked_step(id, blocked, flags.float),
        }
    }

    /// Moves actor `id` along `from -> to`, standing at `feet_z`, and
    /// crosses the special lines on the way. Returns whether it moved.
    fn step_to(
        &mut self,
        id: ActorId,
        (from, to): (MapPoint, MapPoint),
        feet_z: f64,
        player: Option<SightBody>,
    ) -> bool {
        let moved = self.set_actor_pose(id, to, feet_z);
        if moved {
            if let Some(actor) = self.actor_mut(id) {
                actor.in_float = false;
            }
            self.cross_special_lines(id, from, player);
        }
        moved
    }

    /// What a blocked step does instead: a floating actor rises or sinks
    /// toward the floor it lacks the height for; an actor blocked by lines it
    /// uses stops and opens their doors. Returns whether this counts as a
    /// move.
    fn blocked_step(
        &mut self,
        id: ActorId,
        blocked: MoveBlocked,
        floats: bool,
    ) -> bool {
        if floats && let Some(floor_z) = blocked.float_floor {
            let Some(actor) = self.actor(id) else { return false };
            let (position, feet_z) = (actor.position(), actor.feet_z);
            let feet_z = if feet_z < floor_z {
                feet_z + FLOAT_SPEED
            } else {
                feet_z - FLOAT_SPEED
            };
            self.set_actor_pose(id, position, feet_z);
            if let Some(actor) = self.actor_mut(id) {
                actor.in_float = true;
            }
            return true;
        }
        if blocked.lines.is_empty() {
            return false;
        }
        if let Some(actor) = self.actor_mut(id) {
            actor.move_direction = None;
        }
        let uses_blocker =
            blocked.line.is_some_and(|line| blocked.lines.contains(&line));
        let used: Vec<_> = blocked
            .lines
            .into_iter()
            .filter(|&line| self.monster_activates_line(line, floats))
            .collect();
        self.queue_monster_line_uses(id, used);
        // QUIRK: a monster in a door's track stops there each time it opens
        // the door, as in `P_Move`. Boom's goes on another way 9 times in 10,
        // and as seldom if the door itself is in the way; the odds are MBF's.
        if self.profile().monsters_stick_in_door_tracks() {
            return true;
        }
        (self.random_mut().byte() >= OTHER_CHOICE_ROLL) != uses_blocker
    }

    /// Whether a monster walking into `line` uses it, as classic
    /// `P_UseSpecialLine` allows: a line it activates, or a locked manual
    /// door it stalls at.
    fn monster_uses_line(&self, line: usize, floats: bool) -> bool {
        self.monster_use_trigger(line, floats).is_some_and(
            |(trigger, secret)| {
                trigger.monsters_stall && !secret
                    || trigger.fires(
                        trigger.activation,
                        LineActivator::Monster,
                        secret,
                    )
            },
        )
    }

    /// Whether a monster walking into `line` starts its action.
    fn monster_activates_line(&self, line: usize, floats: bool) -> bool {
        self.monster_use_trigger(line, floats).is_some_and(
            |(trigger, secret)| {
                trigger.fires(
                    trigger.activation,
                    LineActivator::Monster,
                    secret,
                )
            },
        )
    }

    /// The use trigger of a two-sided line that does not block the monster,
    /// and whether the line is flagged secret.
    fn monster_use_trigger(
        &self,
        line: usize,
        floats: bool,
    ) -> Option<(Trigger, bool)> {
        let line = self.line(line)?;
        let trigger = line.special.trigger?;
        (line.back.is_some()
            && line.flags & BLOCKING_LINE == 0
            && !line.blocks_monster(floats)
            && trigger.activation.by_use())
        .then_some((trigger, line.has_secret_flag()))
    }

    /// Classic `P_TryMove` checks for a monster: blocking lines and bodies,
    /// standing room, a step of at most 24 units and, unless the actor may
    /// drop off or float, no drop deeper than a step. Returns the floor
    /// height at `destination`, or why the move is blocked.
    pub(super) fn try_move(
        &self,
        actor: &RuntimeActor,
        destination: MapPoint,
        flags: ActorFlags,
        player: Option<SightBody>,
    ) -> Result<f64, MoveBlocked> {
        let Some(query) = query_position(self, actor.body_at(destination))
        else {
            return Err(MoveBlocked {
                lines: Vec::new(),
                line: None,
                float_floor: None,
            });
        };
        let floor = query.geometry.floor_z;
        let ceiling = query.geometry.ceiling_z;
        let doll = actor.is_voodoo_doll();
        let blocked_line = |&index: &usize| {
            self.line(index).is_some_and(|line| {
                if doll {
                    line.blocks_players()
                } else {
                    !flags.friend && line.blocks_monster(flags.float)
                }
            })
        };
        let body_in_the_way = || {
            query.blocking_actor.is_some()
                || overlapping_solid_thing(
                    self,
                    destination,
                    actor.feet_z,
                    actor.radius(),
                    actor.height,
                    false,
                )
                .is_some()
                || player.is_some_and(|player| {
                    self.player_in_the_way(actor, destination, player)
                })
        };
        let stopped_by_bodies =
            actor.is_solid() || !self.profile().nonsolid_actors_pass_bodies();
        let position_blocked = !query.geometry.fits()
            || query.contacted_lines.iter().any(blocked_line)
            || (stopped_by_bodies && body_in_the_way());
        let fits_opening = !position_blocked && ceiling - floor >= actor.height;
        let blocked = !fits_opening
            || ceiling - actor.feet_z < actor.height
            || floor - actor.feet_z > MAX_STEP_HEIGHT
            || is_too_slow_to_climb(actor, floor)
            || (!flags.dropoff
                && !flags.float
                && self.refuses_ledge(actor, floor, query.dropoff_z));
        if !blocked {
            return Ok(floor);
        }
        let line = self.line_in_the_way(
            destination,
            &query.contacted_lines,
            flags.float,
        );
        let lines = query
            .contacted_lines
            .into_iter()
            .filter(|&line| self.monster_uses_line(line, flags.float))
            .collect();
        let float_floor = fits_opening.then_some(floor);
        Err(MoveBlocked { lines, line, float_floor })
    }

    /// Whether `player` keeps `actor`, which is no missile, from
    /// `destination`. Heights count only when things are not infinitely tall.
    /// Source: `PIT_CheckThing`.
    pub(super) fn player_in_the_way(
        &self,
        actor: &RuntimeActor,
        destination: MapPoint,
        player: SightBody,
    ) -> bool {
        // QUIRK: as in `PIT_CheckThing`. Switched by `infinitely_tall_things`.
        if self.profile().flags.infinitely_tall_things {
            over_or_under_player(actor, destination, player)
        } else {
            overlaps_player(actor, destination, player)
        }
    }

    /// The one of `touched` that keeps a monster from `destination`: the first
    /// that lets no monster pass, else the last that narrows the opening.
    /// Source: `blockline`.
    fn line_in_the_way(
        &self,
        destination: MapPoint,
        touched: &[usize],
        floats: bool,
    ) -> Option<usize> {
        let stands_in = self.point_sector(destination).ok()?;
        let sector = self.sector(stands_in)?;
        let (mut floor, mut ceiling) =
            (sector.floor_height, sector.ceiling_height);
        let mut narrowest = None;
        for &index in touched {
            let line = self.line(index)?;
            let Some((front, back)) = self
                .line_sectors(line)
                .filter(|_| !stops_monster(line, floats))
            else {
                return Some(index);
            };
            let opening = front.opening_with(back);
            if opening.floor > floor || opening.ceiling < ceiling {
                floor = floor.max(opening.floor);
                ceiling = ceiling.min(opening.ceiling);
                narrowest = Some(index);
            }
        }
        narrowest
    }
}

/// Whether no monster, or none that does not float, passes `line`, however its
/// sectors lie.
pub(super) fn stops_monster(line: &RuntimeLine, floats: bool) -> bool {
    line.is_one_sided()
        || line.flags & BLOCKING_LINE != 0
        || line.blocks_monster(floats)
}

/// Why classic `P_TryMove` refused a move.
pub(super) struct MoveBlocked {
    /// The touched lines the actor uses. Source: `spechit`.
    lines: Vec<usize>,
    /// The touched line in the way, if one is. Source: `blockline`.
    line: Option<usize>,
    /// The floor height at the destination when the actor would fit there
    /// at another height. Source: `floatok` and `tmfloorz`.
    float_floor: Option<f64>,
}

/// Turns 45 degrees toward `direction`, from the angle rounded down to a
/// multiple of 45, as classic `A_Chase` does each call.
fn turn_toward(angle_degrees: u16, direction: MoveDirection) -> u16 {
    let snapped = angle_degrees % 360 / 45 * 45;
    let target = u16::from(direction.index()) * 45;
    match (snapped + 360 - target) % 360 {
        0 => snapped,
        1..180 => (snapped + 315) % 360,
        _ => (snapped + 45) % 360,
    }
}

/// The diagonal toward a point `dx`, `dy` away.
const fn diagonal_toward(dx: f64, dy: f64) -> MoveDirection {
    match (dy < 0.0, dx > 0.0) {
        (false, false) => MoveDirection::NorthWest,
        (false, true) => MoveDirection::NorthEast,
        (true, false) => MoveDirection::SouthWest,
        (true, true) => MoveDirection::SouthEast,
    }
}

pub(super) fn overlaps_player(
    actor: &RuntimeActor,
    destination: MapPoint,
    player: SightBody,
) -> bool {
    actor.feet_z < player.feet_z + player.height
        && player.feet_z < actor.feet_z + actor.height
        && over_or_under_player(actor, destination, player)
}

/// Whether the boxes of `actor` at `destination` and of `player` overlap,
/// whatever their heights.
fn over_or_under_player(
    actor: &RuntimeActor,
    destination: MapPoint,
    player: SightBody,
) -> bool {
    let reach = actor.radius() + PLAYER_RADIUS;
    (destination.x - player.position.x).abs() < reach
        && (destination.y - player.position.y).abs() < reach
}

/// Whether `actor` is tipping over a ledge and too slow to get back up to
/// `floor`. Source: `P_TryMove` in MBF.
fn is_too_slow_to_climb(actor: &RuntimeActor, floor: f64) -> bool {
    let [x, y, _] = actor.momentum;
    actor.balance.falling && floor - actor.feet_z > x * x + y * y
}

#[cfg(test)]
mod tests;
