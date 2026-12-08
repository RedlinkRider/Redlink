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

/// Returns dynamic actor cylinders intersected by a 3D segment, nearest first.
/// This query only reports candidates; weapon rules and damage stay with combat.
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
    let mut hits: Vec<_> = level
        .actors()
        .filter(|actor| Some(actor.id()) != ignore_actor)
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
/// enters and leaves a circle.
pub(crate) fn segment_circle_fractions(
    start: MapPoint,
    end: MapPoint,
    center: MapPoint,
    radius: f64,
) -> Option<(f64, f64)> {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let fx = start.x - center.x;
    let fy = start.y - center.y;
    let a = dx * dx + dy * dy;
    let c = fx * fx + fy * fy - radius * radius;
    if a == 0.0 {
        return (c <= 0.0).then_some((0.0, 1.0));
    }
    let b = 2.0 * (fx * dx + fy * dy);
    let discriminant = b * b - 4.0 * a * c;
    if discriminant < 0.0 {
        return None;
    }
    let root = discriminant.sqrt();
    Some(((-b - root) / (2.0 * a), (-b + root) / (2.0 * a)))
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
        segment_circle_fractions(start.position, end.position, center, radius)?;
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
