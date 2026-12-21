//! Traces through actor bodies: where a straight path enters each box or
//! cylinder it crosses.

use super::line_trace::trace_fraction;
use super::{ActorId, MapPoint, RuntimeLevel};

/// A point on a three-dimensional actor trace, in map units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActorTracePoint {
    /// Horizontal coordinates.
    pub position: MapPoint,
    /// Height above the map origin.
    pub z: f64,
}

/// Dynamic actor touched by a 3D segment trace.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActorTraceHit {
    /// Identity of the intersected actor in this level.
    pub actor: ActorId,
    /// Distance along the trace, normalized to `0..=1`.
    pub fraction: f64,
}

/// Returns dynamic actor boxes intersected by a 3D segment, nearest first,
/// skipping those the original's blockmap misses when the level's profile
/// says so. This query only reports candidates; weapon rules and damage
/// stay with combat.
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_engine::{ActorTracePoint, MapPoint, trace_actors};
///
/// let level = room::level()?;
/// let at = |x| ActorTracePoint { position: MapPoint { x, y: 0.0 }, z: 32.0 };
/// let hits = trace_actors(&level, at(0.0), at(-128.0), None);
/// assert_eq!(hits.len(), 1);
/// let imp = level.actor(hits[0].actor).ok_or("no actor")?;
/// assert_eq!(imp.type_id(), Some(3001));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn trace_actors(
    level: &RuntimeLevel,
    start: ActorTracePoint,
    end: ActorTracePoint,
    ignore_actor: Option<ActorId>,
) -> Vec<ActorTraceHit> {
    trace_actor_intersections(level, start, end, ignore_actor, false)
}

pub(crate) fn hitscan_actors(
    level: &RuntimeLevel,
    start: ActorTracePoint,
    end: ActorTracePoint,
    ignore_actor: Option<ActorId>,
) -> Vec<ActorTraceHit> {
    trace_actor_intersections(
        level,
        start,
        end,
        ignore_actor,
        level.profile().flags.hitscan_thing_diagonal,
    )
}

fn trace_actor_intersections(
    level: &RuntimeLevel,
    start: ActorTracePoint,
    end: ActorTracePoint,
    ignore_actor: Option<ActorId>,
    diagonal: bool,
) -> Vec<ActorTraceHit> {
    if !start.position.is_finite()
        || !start.z.is_finite()
        || !end.position.is_finite()
        || !end.z.is_finite()
    {
        return Vec::new();
    }
    let blocks = level.shot_blocks(start.position, end.position);
    let mut hits: Vec<_> = level
        .shot_actors(&blocks, start.position, end.position)
        .filter(|actor| Some(actor.id()) != ignore_actor)
        .filter_map(|actor| {
            let feet = ActorTracePoint {
                position: actor.position(),
                z: actor.feet_z(),
            };
            hitscan_thing_fraction(
                start,
                end,
                feet,
                actor.radius(),
                actor.height(),
                diagonal,
            )
            .map(|fraction| ActorTraceHit { actor: actor.id(), fraction })
        })
        .collect();
    hits.sort_unstable_by(|a, b| {
        a.fraction.total_cmp(&b.fraction).then(a.actor.cmp(&b.actor))
    });
    hits
}

/// The intercept of the same box diagonal Doom picks in PIT_AddThingIntercepts.
pub(crate) fn segment_diagonal_fraction(
    start: MapPoint,
    end: MapPoint,
    center: MapPoint,
    radius: f64,
) -> Option<f64> {
    let fixed_delta = |delta: f64| (delta * 65536.0).round() as i32;
    let dx = fixed_delta(end.x - start.x);
    let dy = fixed_delta(end.y - start.y);
    // QUIRK: the sign of the fixed-point XOR picks the diagonal, as in
    // PIT_AddThingIntercepts. Equal deltas give zero, so not positive.
    let y = if dx ^ dy > 0 { radius } else { -radius };
    trace_fraction(
        start,
        end,
        MapPoint { x: center.x - radius, y: center.y + y },
        MapPoint { x: center.x + radius, y: center.y - y },
    )
}

/// Fractions along `start -> end`, unbounded, where the line through them
/// enters and leaves the square of half-width `radius` around `center`.
pub(crate) fn segment_box_fractions(
    start: MapPoint,
    end: MapPoint,
    center: MapPoint,
    radius: f64,
) -> Option<(f64, f64)> {
    let mut enter = f64::NEG_INFINITY;
    let mut leave = f64::INFINITY;
    for (from, to, middle) in
        [(start.x, end.x, center.x), (start.y, end.y, center.y)]
    {
        let delta = to - from;
        let (low, high) = (middle - radius - from, middle + radius - from);
        if delta == 0.0 {
            if low > 0.0 || high < 0.0 {
                return None;
            }
            continue;
        }
        let (first, second) = (low / delta, high / delta);
        enter = enter.max(first.min(second));
        leave = leave.min(first.max(second));
    }
    (enter <= leave).then_some((enter, leave))
}

pub(crate) fn hitscan_thing_fraction(
    start: ActorTracePoint,
    end: ActorTracePoint,
    feet: ActorTracePoint,
    radius: f64,
    height: f64,
    diagonal: bool,
) -> Option<f64> {
    let (horizontal_min, horizontal_max) = if diagonal {
        let fraction = segment_diagonal_fraction(
            start.position,
            end.position,
            feet.position,
            radius,
        )?;
        (fraction, fraction)
    } else {
        segment_box_fractions(
            start.position,
            end.position,
            feet.position,
            radius,
        )?
    };
    let feet_z = feet.z;
    let dz = end.z - start.z;
    let (vertical_min, vertical_max) = if dz == 0.0 {
        if start.z < feet_z || start.z > feet_z + height {
            return None;
        }
        (0.0, 1.0)
    } else {
        let first = (feet_z - start.z) / dz;
        let second = (feet_z + height - start.z) / dz;
        (first.min(second), first.max(second))
    };
    let first = horizontal_min.max(vertical_min).max(0.0);
    let last = horizontal_max.min(vertical_max).min(1.0);
    (first <= last).then_some(first)
}
