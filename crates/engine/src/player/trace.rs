use crate::level::{ActorId, MapPoint, RuntimeLevel};

/// A point on a three-dimensional actor trace, in map units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActorTracePoint {
    pub position: MapPoint,
    pub z: f64,
}

/// Dynamic actor touched by a 3D segment trace.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActorTraceHit {
    pub actor: ActorId,
    /// Distance along the trace, normalized to `0..=1`.
    pub fraction: f64,
}

/// Returns dynamic actor boxes intersected by a 3D segment, nearest first,
/// skipping those the original's blockmap misses when the level's profile
/// says so. This query only reports candidates; weapon rules and damage
/// stay with combat.
#[must_use]
pub fn trace_actors(
    level: &RuntimeLevel,
    start: ActorTracePoint,
    end: ActorTracePoint,
    ignore_actor: Option<ActorId>,
) -> Vec<ActorTraceHit> {
    if !start.position.x.is_finite()
        || !start.position.y.is_finite()
        || !start.z.is_finite()
        || !end.position.x.is_finite()
        || !end.position.y.is_finite()
        || !end.z.is_finite()
    {
        return Vec::new();
    }
    let blocks = level.shot_blocks(start.position, end.position);
    let mut hits: Vec<_> = level
        .actors()
        .filter(|actor| Some(actor.id()) != ignore_actor)
        .filter(|actor| blocks.reaches(actor.position()))
        .filter_map(|actor| {
            segment_cylinder_fraction(
                start,
                end,
                actor.position(),
                actor.feet_z(),
                actor.radius(),
                actor.height(),
            )
            .map(|fraction| ActorTraceHit { actor: actor.id(), fraction })
        })
        .collect();
    hits.sort_unstable_by(|a, b| {
        a.fraction.total_cmp(&b.fraction).then(a.actor.cmp(&b.actor))
    });
    hits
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

pub(crate) fn segment_cylinder_fraction(
    start: ActorTracePoint,
    end: ActorTracePoint,
    center: MapPoint,
    feet_z: f64,
    radius: f64,
    height: f64,
) -> Option<f64> {
    let (horizontal_min, horizontal_max) =
        segment_box_fractions(start.position, end.position, center, radius)?;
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
