//! The classic `Chase` action function and monster walking.

use super::super::{MapPoint, RuntimeLevel, SightBody};
use super::{ActorId, RuntimeActor};
use crate::player::{
    MAX_STEP_HEIGHT, PLAYER_RADIUS, overlapping_solid_thing, query_position,
};
use crate::specials::{Activation, LineAction, Trigger};
use redlink_definitions::actors::ActorClass;
use redlink_definitions::actors::{ActorFlags, StateLabel};

/// Line flag that blocks everything.
const BLOCKING: u32 = 0x0001;
/// Line flag that blocks monsters only.
pub(super) const BLOCK_MONSTERS: u32 = 0x0002;
/// Line flag that hides a line on the automap; monsters do not use it.
const SECRET: u32 = 0x0020;
/// Per-axis step of a diagonal move, from the classic tables (47000/65536).
const DIAGONAL: f64 = 47_000.0 / 65_536.0;
/// Distance along an axis within which `Chase` does not walk along it.
const AXIS_DEAD_ZONE: f64 = 10.0;
/// How far a floating monster rises or sinks per tic. Source: `FLOATSPEED`.
pub(super) const FLOAT_SPEED: f64 = 4.0;

/// One of the eight directions a monster walks in. Source: `movedir`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum MoveDirection {
    East,
    NorthEast,
    North,
    NorthWest,
    West,
    SouthWest,
    South,
    SouthEast,
}

impl MoveDirection {
    const fn from_index(index: u8) -> Self {
        match index % 8 {
            0 => Self::East,
            1 => Self::NorthEast,
            2 => Self::North,
            3 => Self::NorthWest,
            4 => Self::West,
            5 => Self::SouthWest,
            6 => Self::South,
            _ => Self::SouthEast,
        }
    }

    const fn index(self) -> u8 {
        self as u8
    }

    const fn opposite(self) -> Self {
        Self::from_index(self.index() + 4)
    }

    pub(super) const fn step(self) -> (f64, f64) {
        match self {
            Self::East => (1.0, 0.0),
            Self::NorthEast => (DIAGONAL, DIAGONAL),
            Self::North => (0.0, 1.0),
            Self::NorthWest => (-DIAGONAL, DIAGONAL),
            Self::West => (-1.0, 0.0),
            Self::SouthWest => (-DIAGONAL, -DIAGONAL),
            Self::South => (0.0, -1.0),
            Self::SouthEast => (DIAGONAL, -DIAGONAL),
        }
    }
}

impl RuntimeLevel {
    /// `Chase`: counts down the reaction time and threshold, turns toward the move
    /// direction and attacks or walks toward the target. Without a live
    /// target the actor looks all around, then returns to its `Spawn` state.
    /// After a missile attack it moves before it may attack again.
    pub(super) fn chase(&mut self, id: ActorId, player: Option<SightBody>) {
        let fast = self.fast_monsters();
        let target = self.target_body(id, player);
        let Some(actor) = self.actors.get_mut(id) else { return };
        actor.reaction_time = actor.reaction_time.saturating_sub(1);
        actor.threshold = match target {
            Some(_) => actor.threshold.saturating_sub(1),
            None => 0,
        };
        if let Some(direction) = actor.move_direction {
            actor.angle_degrees = turn_toward(actor.angle_degrees, direction);
        }
        let Some(target) = target else {
            if !self.look_for_player(id, player, true) {
                self.enter_label(id, StateLabel::Spawn, player);
            }
            return;
        };
        if std::mem::take(&mut actor.just_attacked) {
            if !fast {
                self.new_chase_direction(id, target.position, player);
            }
            return;
        }
        if self.chase_attack(id, target, player) {
            return;
        }
        let Some(actor) = self.actors.get_mut(id) else { return };
        actor.move_count = actor.move_count.saturating_sub(1);
        if actor.move_count < 0 || !self.move_actor(id, player) {
            self.new_chase_direction(id, target.position, player);
        }
        let sound = self
            .actors
            .get(id)
            .and_then(|actor| actor.state)
            .and_then(|state| state.definition().class.active_sound());
        if sound.is_some()
            && (self.level_tics as u64)
                .wrapping_mul(0x9E37_79B9)
                .wrapping_add(id.sound_origin_key())
                .to_le_bytes()[3]
                < 3
        {
            self.actor_sound(id, ActorClass::active_sound);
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
        let Some(actor) = self.actors.get(id) else { return false };
        let Some(states) = actor.state.map(|state| &state.definition().states)
        else {
            return false;
        };
        if states.melee.is_some() && self.in_melee_range(actor, target) {
            self.actor_sound(id, ActorClass::attack_sound);
            self.enter_label(id, StateLabel::Melee, player);
            return true;
        }
        let may_fire = states.missile.is_some()
            && (self.fast_monsters() || actor.move_count == 0);
        if !may_fire || !self.decides_missile_attack(id, target) {
            return false;
        }
        self.enter_label(id, StateLabel::Missile, player);
        if let Some(actor) = self.actors.get_mut(id) {
            actor.just_attacked = true;
        }
        true
    }

    /// Classic `P_NewChaseDir`: picks a direction toward `target`, trying the
    /// diagonal, then each axis, the old direction and finally every other
    /// direction, avoiding turning around until last.
    fn new_chase_direction(
        &mut self,
        id: ActorId,
        target: MapPoint,
        player: Option<SightBody>,
    ) {
        let Some(actor) = self.actors.get(id) else { return };
        let old = actor.move_direction;
        let turnaround = old.map(MoveDirection::opposite);
        let dx = target.x - actor.position.x;
        let dy = target.y - actor.position.y;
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
        if self.random.byte() > 200 || dy.abs() > dx.abs() {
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
        if let Some(actor) = self.actors.get_mut(id) {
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
        let clockwise = self.random.byte() & 1 == 0;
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
        if let Some(actor) = self.actors.get_mut(id) {
            actor.move_direction = Some(direction);
        }
        if !self.move_actor(id, player) {
            return false;
        }
        let count = self.random.byte() & 15;
        if let Some(actor) = self.actors.get_mut(id) {
            actor.move_count = i16::from(count);
        }
        true
    }

    /// Classic `P_Move`: one step of the actor's speed in its move
    /// direction. Walking actors stand on the floor they reach. A floating
    /// actor that only lacks the height to move rises or sinks 4 units
    /// instead. A step blocked by lines the actor uses stops the actor and
    /// counts as a successful move; the doors among them are queued for the
    /// sector movers to open.
    fn move_actor(&mut self, id: ActorId, player: Option<SightBody>) -> bool {
        let Some(actor) = self.actors.get(id) else { return false };
        let (Some(direction), Some(state)) =
            (actor.move_direction, actor.state)
        else {
            return false;
        };
        let definition = state.definition();
        let speed = f64::from(definition.speed);
        let (step_x, step_y) = direction.step();
        let destination = MapPoint {
            x: actor.position.x + speed * step_x,
            y: actor.position.y + speed * step_y,
        };
        let from = actor.position;
        match self.try_move(actor, destination, definition.flags, player) {
            Ok(floor_z) => {
                let feet_z =
                    if definition.flags.float { actor.feet_z } else { floor_z };
                self.step_to(id, (from, destination), feet_z, player)
            }
            Err(blocked) => {
                self.blocked_step(id, blocked, definition.flags.float)
            }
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
            if let Some(actor) = self.actors.get_mut(id) {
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
            let Some(actor) = self.actors.get(id) else { return false };
            let (position, feet_z) = (actor.position, actor.feet_z);
            let feet_z = if feet_z < floor_z {
                feet_z + FLOAT_SPEED
            } else {
                feet_z - FLOAT_SPEED
            };
            self.set_actor_pose(id, position, feet_z);
            if let Some(actor) = self.actors.get_mut(id) {
                actor.in_float = true;
            }
            return true;
        }
        if blocked.lines.is_empty() {
            return false;
        }
        if let Some(actor) = self.actors.get_mut(id) {
            actor.move_direction = None;
        }
        let doors: Vec<_> = blocked
            .lines
            .into_iter()
            .filter(|&line| self.monster_opens_door(line))
            .collect();
        self.events.monster_line_uses.extend(doors);
        true
    }

    /// Whether a monster walking into `line` uses it, as classic
    /// `P_UseSpecialLine` allows: a manual door special monsters may open
    /// or stall at, on a two-sided line that neither blocks nor is secret.
    fn monster_uses_line(&self, line: usize) -> bool {
        self.manual_door_trigger(line)
            .is_some_and(|trigger| trigger.monsters || trigger.monsters_stall)
    }

    /// Whether a monster walking into `line` opens its door.
    fn monster_opens_door(&self, line: usize) -> bool {
        self.manual_door_trigger(line).is_some_and(|trigger| trigger.monsters)
    }

    /// The trigger of a manual door special on a two-sided line that neither
    /// blocks nor is secret.
    fn manual_door_trigger(&self, line: usize) -> Option<Trigger> {
        let line = self.line(line)?;
        let trigger = line.special.trigger?;
        (line.back.is_some()
            && line.flags & (BLOCKING | BLOCK_MONSTERS | SECRET) == 0
            && matches!(line.special.action, LineAction::Door(_))
            && trigger.activation == Activation::Manual)
            .then_some(trigger)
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
            return Err(MoveBlocked { lines: Vec::new(), float_floor: None });
        };
        let floor = query.geometry.floor_z;
        let ceiling = query.geometry.ceiling_z;
        let position_blocked = !query.fits()
            || query.contacted_lines.iter().any(|&index| {
                self.line(index)
                    .is_some_and(|line| line.flags & BLOCK_MONSTERS != 0)
            })
            || overlapping_solid_thing(
                self,
                destination,
                actor.feet_z,
                actor.radius,
                actor.height,
                false,
            )
            .is_some()
            || player.is_some_and(|player| {
                overlaps_player(actor, destination, player)
            });
        let fits_opening = !position_blocked && ceiling - floor >= actor.height;
        let blocked = !fits_opening
            || ceiling - actor.feet_z < actor.height
            || floor - actor.feet_z > MAX_STEP_HEIGHT
            || (!flags.dropoff
                && !flags.float
                && floor - query.dropoff_z > MAX_STEP_HEIGHT);
        if !blocked {
            return Ok(floor);
        }
        let lines = query
            .contacted_lines
            .into_iter()
            .filter(|&line| self.monster_uses_line(line))
            .collect();
        Err(MoveBlocked { lines, float_floor: fits_opening.then_some(floor) })
    }
}

/// Why classic `P_TryMove` refused a move.
pub(super) struct MoveBlocked {
    /// The touched lines the actor uses. Source: `spechit`.
    lines: Vec<usize>,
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
    let reach = actor.radius + PLAYER_RADIUS;
    actor.feet_z < player.feet_z + player.height
        && player.feet_z < actor.feet_z + actor.height
        && (destination.x - player.position.x).abs() < reach
        && (destination.y - player.position.y).abs() < reach
}

#[cfg(test)]
mod tests;
