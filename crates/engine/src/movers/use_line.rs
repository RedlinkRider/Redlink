//! The player's use action: finding the lines a use activates.

use crate::level::line_trace::{point_on_front_side, trace_fraction};
use crate::level::{MapPoint, RuntimeLevel};
use crate::player::PlayerBody;

/// Reach of the use action from the body's centre, in map units.
pub const USE_RANGE: f64 = 64.0;

/// A relevant line along the use trace.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum UseTarget {
    /// A line with an action special, and whether the body faces its front.
    Special { line: usize, front_side: bool },
    /// A line without a special that leaves no opening to reach past.
    Blocked { line: usize },
}

/// Traces from the body's centre along its yaw for [`USE_RANGE`] units.
///
/// Lines are visited nearest first; equal distances resolve to the lower
/// line index. A special line ends the trace whether or not it can be used
/// from this side, unless its flag passes the use on under Boom rules, even
/// through a wall. Source: `PTR_UseTraverse`.
pub(crate) fn find_use_targets(
    level: &RuntimeLevel,
    body: &PlayerBody,
) -> Vec<UseTarget> {
    let origin = body.position();
    let yaw = body.yaw_radians();
    let end = MapPoint {
        x: origin.x + USE_RANGE * yaw.cos(),
        y: origin.y + USE_RANGE * yaw.sin(),
    };
    if !end.is_finite() {
        return Vec::new();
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
    let mut targets = Vec::new();
    for (_, index) in hits {
        let Some(line) = level.line(index) else { continue };
        if line.special.is_special() {
            targets.push(UseTarget::Special {
                line: index,
                front_side: point_on_front_side(origin, line.start, line.end),
            });
            if level.passes_use(line) {
                continue;
            }
            break;
        }
        let open = level
            .line_sectors(line)
            .is_some_and(|(front, back)| front.opening_with(back).is_open());
        if !open {
            targets.push(UseTarget::Blocked { line: index });
            break;
        }
    }
    targets
}
