//! Movement in small collision substeps, which slides along whatever
//! blocks it. The classic wall sliding is in `slide.rs`.

use std::borrow::Borrow;
use std::ops::ControlFlow;

use super::contact::{
    blocking_actor_normal, blocking_thing_normal, square_normal,
};
use super::{PlayerBody, PlayerVector, TIC_RATE, add_point, offset_between};
use crate::level::{
    MAX_STEP_HEIGHT, MapPoint, PLAYER_HEIGHT, PositionCheck, RuntimeLevel,
    box_segment_contact, check_position,
};

pub(super) const MAX_SUBSTEP_DISTANCE: f64 = 0.5;
const MAX_SUBSTEPS: u32 = 128;
/// Constraints one displacement substep may slide along before stopping.
const MAX_SLIDE_PASSES: usize = 4;

/// What refused a move.
struct Obstacle {
    /// Unit direction to slide away in; `None` when the move does not go
    /// into it, so sliding cannot help.
    normal: Option<PlayerVector>,
    /// Whether `normal` is that of a line.
    line: bool,
}

impl PlayerBody {
    /// Advances the body by elapsed seconds of its velocity, with no thrust or
    /// friction, and falls for each tic begun. Long frames use bounded
    /// collision substeps.
    #[cfg(test)]
    pub(super) fn advance(
        &mut self,
        mut level: &RuntimeLevel,
        elapsed_seconds: f64,
    ) {
        if !elapsed_seconds.is_finite()
            || elapsed_seconds <= 0.0
            || !self.is_finite()
        {
            return;
        }
        let elapsed = elapsed_seconds.min(0.25);
        let _ = self.advance_displacement(
            &mut level,
            self.velocity.scale(elapsed),
            &mut |_, _, _| ControlFlow::Continue(()),
        );
        for _ in 0..(elapsed * TIC_RATE).ceil() as u32 {
            self.move_vertically(level);
        }
    }

    pub(super) fn advance_displacement<L: Borrow<RuntimeLevel>>(
        &mut self,
        level: &mut L,
        horizontal_displacement: PlayerVector,
        after_step: &mut impl FnMut(&mut L, &mut Self, MapPoint) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let horizontal_displacement = horizontal_displacement
            .clamp_length(MAX_SUBSTEP_DISTANCE * f64::from(MAX_SUBSTEPS));
        let steps = (horizontal_displacement.length() / MAX_SUBSTEP_DISTANCE)
            .ceil()
            .max(1.0) as u32;
        let mut step = horizontal_displacement.scale(1.0 / f64::from(steps));
        for _ in 0..steps {
            let from = self.position;
            step = self.advance_step((*level).borrow(), step);
            if after_step(level, self, from).is_break() {
                step = self.turned_by_silent_teleport(step)?;
            }
        }
        ControlFlow::Continue(())
    }

    /// Takes one substep, and returns the next one: the same, unless the
    /// body bounced off a wall.
    fn advance_step(
        &mut self,
        level: &RuntimeLevel,
        horizontal_delta: PlayerVector,
    ) -> PlayerVector {
        let next = self
            .move_horizontally(level, horizontal_delta)
            .unwrap_or(horizontal_delta);
        // Derived from the resolved position so every horizontal path,
        // including a slide off a ledge, agrees on support. Feet below a
        // floor just stepped onto stay there until the tic's vertical move.
        if let Some(bounds) = check_position(level, self.position) {
            self.grounded = self.feet_z <= bounds.floor_z;
        }
        next
    }

    /// Moves by `delta`, sliding along each constraint that rejects the
    /// remaining displacement. A fully blocked body keeps its position and
    /// loses its horizontal velocity. One that bounces off a wall on ice
    /// stays for this substep; its turned `delta` is returned.
    fn move_horizontally(
        &mut self,
        level: &RuntimeLevel,
        delta: PlayerVector,
    ) -> Option<PlayerVector> {
        let tolerance = delta.length() * 1e-9;
        let mut remaining = delta;
        let mut normals = [PlayerVector::ZERO; MAX_SLIDE_PASSES];
        for pass in 0..=MAX_SLIDE_PASSES {
            let attempted = add_point(self.position, remaining);
            let Some(obstacle) = self.obstacle_at(level, attempted, remaining)
            else {
                self.position = attempted;
                return None;
            };
            let Some(normal) = obstacle.normal else { break };
            let velocity_into = self.velocity.dot(normal);
            let along = PlayerVector { x: -normal.y, y: normal.x };
            if obstacle.line
                && velocity_into < 0.0
                && let Some(left) =
                    self.bounce_on_ice(level, self.momentum(), along)
            {
                let step = delta.length() / self.momentum().length();
                self.slide_at(left.scale(TIC_RATE));
                return Some(left.scale(step));
            }
            let into = remaining.dot(normal);
            let Some(slot) = normals.get_mut(pass) else { break };
            remaining = remaining.add(normal.scale(-into));
            *slot = normal;
            // Sliding along this constraint must not re-enter an earlier
            // one; that is a corner the body cannot leave in this direction.
            if normals
                .iter()
                .take(pass)
                .any(|earlier| remaining.dot(*earlier) < -tolerance)
            {
                break;
            }
            if velocity_into < 0.0 {
                self.slide_at(self.velocity.add(normal.scale(-velocity_into)));
            }
        }
        self.slide_at(PlayerVector::ZERO);
        None
    }

    /// What keeps the body, moving by `delta`, out of `attempted`: a line
    /// before a thing, and a thing before an actor. `None` when it fits.
    fn obstacle_at(
        &self,
        level: &RuntimeLevel,
        attempted: MapPoint,
        delta: PlayerVector,
    ) -> Option<Obstacle> {
        let check = check_position(level, attempted);
        let thing = blocking_thing_normal(level, attempted, self.feet_z, delta);
        let actor =
            blocking_actor_normal(level, attempted, self.feet_z, delta, None);
        if check.is_some_and(|check| self.can_enter(check))
            && thing.is_none()
            && actor.is_none()
        {
            return None;
        }
        // Slide along the first responsible line the displacement actually
        // moves into. A rejection without such a line means the body already
        // overlaps its constraint, which sliding cannot resolve.
        let moves_into = |normal: &PlayerVector| delta.dot(*normal) < 0.0;
        let line = check.and_then(|check| {
            self.constraining_lines_for(check)
                .into_iter()
                .flatten()
                .filter_map(|line| self.constraint_normal(level, line))
                .find(moves_into)
        });
        let normal =
            line.or(thing.filter(moves_into)).or(actor.filter(moves_into));
        Some(Obstacle { normal, line: line.is_some() })
    }

    pub(super) fn can_enter(self, check: PositionCheck) -> bool {
        check.fits()
            && check.ceiling_z - self.feet_z.max(check.floor_z) >= PLAYER_HEIGHT
            && check.floor_z - self.feet_z <= MAX_STEP_HEIGHT
    }

    /// Lines that may be responsible for rejecting `check`, most likely
    /// first.
    ///
    /// A floor that is too high to step onto is reported before a ceiling
    /// that is too low: the ceiling test assumes the body stands on the
    /// destination floor, which is meaningless when that floor is out of
    /// reach. Both are returned because a combined floor and ceiling can
    /// reject a destination whose individual lines are passable.
    fn constraining_lines_for(
        self,
        check: PositionCheck,
    ) -> [Option<usize>; 2] {
        if let Some(line) = check.blocking_line {
            return [Some(line), None];
        }
        if check.floor_z - self.feet_z > MAX_STEP_HEIGHT {
            return [
                check.floor_constraint_line,
                check.ceiling_constraint_line,
            ];
        }
        let destination_feet = self.feet_z.max(check.floor_z);
        if check.ceiling_z - destination_feet < PLAYER_HEIGHT {
            return [
                check.ceiling_constraint_line,
                check.floor_constraint_line,
            ];
        }
        [None, None]
    }

    /// Unit direction from a constraining line toward the body's current
    /// position.
    ///
    /// Contact inside the segment pushes away along its perpendicular, so
    /// the body slides along the line. A segment end touches a side of the
    /// body's square box, so it pushes away along that side's axis and the
    /// body slides past the end as a box does.
    fn constraint_normal(
        self,
        level: &RuntimeLevel,
        line_index: usize,
    ) -> Option<PlayerVector> {
        let line = level.line(line_index)?;
        let along = offset_between(line.start, line.end);
        let length = along.length();
        let (_, amount) =
            box_segment_contact(self.position, line.start, line.end);
        let nearest = add_point(line.start, along.scale(amount));
        let offset = offset_between(nearest, self.position);
        if length == 0.0 || amount <= 0.0 || amount >= 1.0 {
            return (offset.length() > 0.0).then(|| square_normal(offset));
        }
        // Contact inside the segment uses its exact perpendicular, so
        // sliding along an axis-aligned wall leaves the distance to that
        // wall bit-for-bit unchanged.
        let perpendicular =
            PlayerVector { x: -along.y, y: along.x }.scale(1.0 / length);
        let side = offset.dot(perpendicular);
        if side == 0.0 {
            return None;
        }
        Some(if side < 0.0 { perpendicular.scale(-1.0) } else { perpendicular })
    }
}
