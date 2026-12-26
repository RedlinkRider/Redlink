//! Wall sliding as the original does it: corner traces find the wall, the
//! body moves up to it and keeps the rest of its move along it. Source:
//! `P_XYMovement`, `P_SlideMove`, `PTR_SlideTraverse` and `P_HitSlideLine`.

use std::borrow::Borrow;
use std::f64::consts::{PI, TAU};
use std::ops::ControlFlow;

use super::contact::{blocking_actor_normal, blocking_thing_normal};
use super::movement::MAX_MOMENTUM;
use super::{PlayerBody, PlayerVector, TIC_RATE, add_point, offset_between};
use crate::level::line_trace::point_on_front_side;
use crate::level::{
    MAX_STEP_HEIGHT, MapPoint, Opening, PLAYER_HEIGHT, PLAYER_RADIUS,
    RuntimeLevel, RuntimeLine, check_position,
};

/// A move longer than this along either axis is tried in halves; in the
/// original only toward positive x or y. Source: `MAXMOVE/2` in
/// `P_XYMovement`.
const HALF_MOVE: f64 = MAX_MOMENTUM / 2.0;
/// How far short of the wall the body stops, as a fraction of its move.
/// Source: `0x800` in `P_SlideMove`.
const SLIDE_FUDGE: f64 = 0x800 as f64 / 65536.0;
/// Wall traces before the body falls back to moving along one axis.
const SLIDE_ATTEMPTS: usize = 2;
/// The longest trace, along either axis, the original tests against whole
/// lines. Source: `FRACUNIT*16` in `PIT_AddLineIntercepts`.
const SHORT_TRACE: f64 = 16.0;

/// Positions a move was refused at since items were last collected, kept
/// without allocating; moves past the room are not recorded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BlockedMoves {
    positions: [MapPoint; BLOCKED_MOVE_ROOM],
    len: usize,
}

/// More refused moves than a tic's halves and slide attempts make.
const BLOCKED_MOVE_ROOM: usize = 16;

impl Default for BlockedMoves {
    fn default() -> Self {
        Self {
            positions: [MapPoint { x: 0.0, y: 0.0 }; BLOCKED_MOVE_ROOM],
            len: 0,
        }
    }
}

impl BlockedMoves {
    fn push(&mut self, position: MapPoint) {
        if let Some(slot) = self.positions.get_mut(self.len) {
            *slot = position;
            self.len += 1;
        }
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &MapPoint> {
        self.positions.iter().take(self.len)
    }
}

impl PlayerBody {
    /// Moves by the tic's momentum in at most two halves, sliding along
    /// whatever blocks each. Source: `P_XYMovement`.
    pub(super) fn classic_xy_move<L: Borrow<RuntimeLevel>>(
        &mut self,
        level: &mut L,
        after_step: &mut impl FnMut(&mut L, &mut Self, MapPoint) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let mut remaining = self.momentum();
        let positive_only = Borrow::<RuntimeLevel>::borrow(level)
            .profile()
            .flags
            .positive_moves_split_only;
        // QUIRK: only positive moves are split, as in `P_XYMovement`.
        // Switched by `positive_moves_split_only`.
        let split = |delta: f64| {
            (if positive_only { delta } else { delta.abs() }) > HALF_MOVE
        };
        loop {
            let step = if split(remaining.x) || split(remaining.y) {
                remaining.scale(0.5)
            } else {
                remaining
            };
            remaining = remaining.add(step.scale(-1.0));
            let target = add_point(self.position, step);
            let flow = match self.try_move(level, target, after_step) {
                ControlFlow::Continue(true) => ControlFlow::Continue(()),
                ControlFlow::Continue(false) => {
                    self.slide_move(level, after_step)
                }
                ControlFlow::Break(()) => ControlFlow::Break(()),
            };
            if flow.is_break() {
                remaining = self.turned_by_silent_teleport(remaining)?;
            }
            if remaining == PlayerVector::ZERO {
                return ControlFlow::Continue(());
            }
        }
    }

    /// What is left of a move that a crossed line broke off: `rest`, turned
    /// with the body, after a silent teleport, and otherwise nothing.
    pub(super) fn turned_by_silent_teleport(
        &mut self,
        rest: PlayerVector,
    ) -> ControlFlow<(), PlayerVector> {
        let Some(arrival) = self.silent_teleport.take() else {
            return ControlFlow::Break(());
        };
        let [x, y] = arrival.turned([rest.x, rest.y]);
        ControlFlow::Continue(PlayerVector { x, y })
    }

    /// Moves to `to` if the body fits there. Source: `P_TryMove`.
    fn try_move<L: Borrow<RuntimeLevel>>(
        &mut self,
        level: &mut L,
        to: MapPoint,
        after_step: &mut impl FnMut(&mut L, &mut Self, MapPoint) -> ControlFlow<()>,
    ) -> ControlFlow<(), bool> {
        let map = (*level).borrow();
        let offset = offset_between(self.position, to);
        let check = check_position(map, to).filter(|&check| {
            self.can_enter(check)
                && blocking_thing_normal(map, to, self.feet_z, offset).is_none()
                && blocking_actor_normal(map, to, self.feet_z, offset, None)
                    .is_none()
        });
        let Some(check) = check else {
            self.blocked_moves.push(to);
            return ControlFlow::Continue(false);
        };
        let from = self.position;
        self.position = to;
        self.grounded = self.feet_z <= check.floor_z;
        after_step(level, self, from)?;
        ControlFlow::Continue(true)
    }

    /// Moves up to the nearest wall the box's leading corners run into and
    /// keeps the rest of the momentum along it. When no wall is found, as
    /// against a thing, the body tries each axis alone. On ice it may bounce
    /// off the wall, by the original's approximate length as well. Source:
    /// `P_SlideMove`.
    fn slide_move<L: Borrow<RuntimeLevel>>(
        &mut self,
        level: &mut L,
        after_step: &mut impl FnMut(&mut L, &mut Self, MapPoint) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        for _ in 0..SLIDE_ATTEMPTS {
            let momentum = self.momentum();
            let Some((fraction, line)) =
                self.nearest_slide_line((*level).borrow(), momentum)
            else {
                break;
            };
            let before = fraction - SLIDE_FUDGE;
            if before > 0.0 {
                let target = add_point(self.position, momentum.scale(before));
                if !self.try_move(level, target, after_step)? {
                    break;
                }
            }
            let rest = 1.0 - fraction;
            if rest <= 0.0 {
                return ControlFlow::Continue(());
            }
            let map = (*level).borrow();
            let Some(line) = map.line(line) else { break };
            let rest = momentum.scale(rest);
            let along = offset_between(line.start, line.end);
            let slide = match self.bounce_on_ice(map, rest, along) {
                Some(bounce) if along.x != 0.0 && along.y != 0.0 => {
                    bounce.scale(approximate_distance(rest) / rest.length())
                }
                Some(bounce) => bounce,
                None => hit_slide_line(line, self.position, rest),
            };
            self.slide_at(slide.scale(TIC_RATE));
            let target = add_point(self.position, slide);
            if self.try_move(level, target, after_step)? {
                return ControlFlow::Continue(());
            }
        }
        self.move_along_one_axis(level, after_step)
    }

    /// Tries the move along y alone, then along x alone. Source: the
    /// `stairstep` fallback in `P_SlideMove`.
    fn move_along_one_axis<L: Borrow<RuntimeLevel>>(
        &mut self,
        level: &mut L,
        after_step: &mut impl FnMut(&mut L, &mut Self, MapPoint) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let momentum = self.momentum();
        let MapPoint { x, y } = self.position;
        let along_y = MapPoint { x, y: y + momentum.y };
        if !self.try_move(level, along_y, after_step)? {
            let along_x = MapPoint { x: x + momentum.x, y };
            self.try_move(level, along_x, after_step)?;
        }
        ControlFlow::Continue(())
    }

    /// The nearest blocking line crossed by a trace from one of the three
    /// leading corners of the box, as a fraction of `momentum`.
    pub(super) fn nearest_slide_line(
        &self,
        level: &RuntimeLevel,
        momentum: PlayerVector,
    ) -> Option<(f64, usize)> {
        // QUIRK: a short trace meets whole lines, as in
        // `PIT_AddLineIntercepts`. Switched by `slide_traces_whole_lines`.
        let whole_lines = level.profile().flags.slide_traces_whole_lines
            && momentum.x.abs() <= SHORT_TRACE
            && momentum.y.abs() <= SHORT_TRACE;
        let mut nearest: Option<(f64, usize)> = None;
        for corner in self.leading_corners(momentum) {
            let hit = self.corner_hit(level, corner, momentum, whole_lines);
            if let Some(hit) = hit
                && nearest.is_none_or(|(best, _)| hit.0 < best)
            {
                nearest = Some(hit);
            }
        }
        nearest
    }

    /// The three corners of the box that lead a move by `momentum`: the
    /// front corner, then the two beside it.
    fn leading_corners(&self, momentum: PlayerVector) -> [MapPoint; 3] {
        let lead = |position: f64, speed: f64| {
            if speed > 0.0 {
                (position + PLAYER_RADIUS, position - PLAYER_RADIUS)
            } else {
                (position - PLAYER_RADIUS, position + PLAYER_RADIUS)
            }
        };
        let (lead_x, trail_x) = lead(self.position.x, momentum.x);
        let (lead_y, trail_y) = lead(self.position.y, momentum.y);
        [
            MapPoint { x: lead_x, y: lead_y },
            MapPoint { x: trail_x, y: lead_y },
            MapPoint { x: lead_x, y: trail_y },
        ]
    }

    /// The nearest blocking line the trace from `corner` by `momentum`
    /// crosses, as a fraction of the move.
    fn corner_hit(
        &self,
        level: &RuntimeLevel,
        corner: MapPoint,
        momentum: PlayerVector,
        whole_lines: bool,
    ) -> Option<(f64, usize)> {
        let end = add_point(corner, momentum);
        let candidates = if whole_lines {
            level.lines_in_crossed_blocks(corner, end)
        } else {
            level.line_candidates(
                MapPoint { x: corner.x.min(end.x), y: corner.y.min(end.y) },
                MapPoint { x: corner.x.max(end.x), y: corner.y.max(end.y) },
            )
        };
        candidates
            .into_iter()
            .filter_map(|index| {
                let line = level.line(index)?;
                if !self.blocks_slide(level, line) {
                    return None;
                }
                corner_crossing(self.position, corner, end, line, whole_lines)
                    .map(|fraction| (fraction, index))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Whether a line stops the body's slide. A one-sided line blocks only
    /// from its front; the blocking flag is not tested. Source:
    /// `PTR_SlideTraverse`.
    fn blocks_slide(&self, level: &RuntimeLevel, line: &RuntimeLine) -> bool {
        let Some((front, back)) = level.line_sectors(line) else {
            return line.back.is_some()
                || point_on_front_side(self.position, line.start, line.end);
        };
        let Opening { floor, ceiling } = front.opening_with(back);
        ceiling - floor < PLAYER_HEIGHT
            || ceiling - self.feet_z < PLAYER_HEIGHT
            || floor - self.feet_z > MAX_STEP_HEIGHT
    }
}

/// Where along `corner -> end` the corner reaches the line from the body's
/// side, `0` if it is already past it within the contact tolerance. Unless
/// `whole_line`, only between the line's ends.
fn corner_crossing(
    center: MapPoint,
    corner: MapPoint,
    end: MapPoint,
    line: &RuntimeLine,
    whole_line: bool,
) -> Option<f64> {
    let along = offset_between(line.start, line.end);
    let side = |point: MapPoint| {
        let offset = offset_between(line.start, point);
        offset.x * along.y - offset.y * along.x
    };
    let (body_side, start_side, end_side) =
        (side(center), side(corner), side(end));
    if body_side == 0.0
        || end_side.signum() == body_side.signum()
        || end_side == 0.0
    {
        return None;
    }
    let crosses = start_side.signum() == body_side.signum();
    let fraction =
        if crosses { start_side / (start_side - end_side) } else { 0.0 };
    let travel = offset_between(corner, end);
    let point = add_point(corner, travel.scale(fraction));
    let length = along.dot(along);
    let on_line = offset_between(line.start, point).dot(along) / length;
    // Beyond the wall's ends, the original's whole-line test counts only a
    // trace that crosses the line, not a corner already past it.
    let counts = (0.0..=1.0).contains(&on_line) || whole_line && crosses;
    (length > 0.0 && counts).then_some(fraction)
}

/// The rest of a move turned along the wall it hit, with the original's
/// approximate length. Source: `P_HitSlideLine`.
fn hit_slide_line(
    line: &RuntimeLine,
    center: MapPoint,
    momentum: PlayerVector,
) -> PlayerVector {
    let along = offset_between(line.start, line.end);
    if along.y == 0.0 {
        return PlayerVector { x: momentum.x, y: 0.0 };
    }
    if along.x == 0.0 {
        return PlayerVector { x: 0.0, y: momentum.y };
    }
    let mut line_angle = along.y.atan2(along.x);
    if !point_on_front_side(center, line.start, line.end) {
        line_angle += PI;
    }
    let mut delta = (momentum.y.atan2(momentum.x) - line_angle).rem_euclid(TAU);
    if delta > PI {
        delta += PI;
    }
    let length = approximate_distance(momentum) * delta.cos();
    PlayerVector { x: length * line_angle.cos(), y: length * line_angle.sin() }
}

/// The original's cheap distance: the sum of the axes less half the
/// smaller. Source: `P_AproxDistance`.
fn approximate_distance(vector: PlayerVector) -> f64 {
    let (x, y) = (vector.x.abs(), vector.y.abs());
    x + y - x.min(y) / 2.0
}
