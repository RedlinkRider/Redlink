//! The player's use action: finding the line a use activates.

use crate::level::line_trace::{point_on_front_side, trace_fraction};
use crate::level::{MapPoint, RuntimeLevel};
use crate::player::PlayerBody;

/// Reach of the use action from the body's centre, in map units.
pub const USE_RANGE: f64 = 64.0;

/// First relevant line along the use trace.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum UseTarget {
    /// A line with an action special, and whether the body faces its front.
    Special { line: usize, front_side: bool },
    /// A line without a special that leaves no opening to reach past.
    Blocked { line: usize },
    /// Nothing within reach.
    Nothing,
}

/// Traces from the body's centre along its yaw for [`USE_RANGE`] units.
///
/// Lines are visited nearest first; equal distances resolve to the lower
/// line index. The first special line ends the trace whether or not it can
/// be used from this side, so a use reaches at most one special.
pub(crate) fn find_use_target(
    level: &RuntimeLevel,
    body: &PlayerBody,
) -> UseTarget {
    let origin = body.position();
    let yaw = body.yaw_radians();
    let end = MapPoint {
        x: origin.x + USE_RANGE * yaw.cos(),
        y: origin.y + USE_RANGE * yaw.sin(),
    };
    if !end.x.is_finite() || !end.y.is_finite() {
        return UseTarget::Nothing;
    }
    let mut hits: Vec<(f64, usize)> = level
        .line_candidates(
            MapPoint { x: origin.x.min(end.x), y: origin.y.min(end.y) },
            MapPoint { x: origin.x.max(end.x), y: origin.y.max(end.y) },
        )
        .into_iter()
        .filter_map(|index| {
            let line = level.line(index)?;
            trace_fraction(origin, end, line.start, line.end)
                .map(|fraction| (fraction, index))
        })
        .collect();
    hits.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    for (_, index) in hits {
        let Some(line) = level.line(index) else { continue };
        if line.special.is_special() {
            return UseTarget::Special {
                line: index,
                front_side: point_on_front_side(origin, line.start, line.end),
            };
        }
        let open = match (line.front, line.back) {
            (Some(front), Some(back)) => level
                .sector(front)
                .zip(level.sector(back))
                .is_some_and(|(front, back)| {
                    front.ceiling_height.min(back.ceiling_height)
                        > front.floor_height.max(back.floor_height)
                }),
            _ => false,
        };
        if !open {
            return UseTarget::Blocked { line: index };
        }
    }
    UseTarget::Nothing
}
