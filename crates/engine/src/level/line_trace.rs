//! Line intersections shared by use tracing and accepted movement.

use super::{MapPoint, RuntimeLevel};

/// A linedef crossed by a movement or trace segment.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LineCrossing {
    /// Index of the crossed linedef in the runtime level.
    pub line: usize,
    /// Whether the actor started on the linedef's front side.
    pub from_front: bool,
}

/// Finds crossings in travel order, using line index to resolve ties.
pub(crate) fn crossings(
    level: &RuntimeLevel,
    from: MapPoint,
    to: MapPoint,
) -> impl Iterator<Item = LineCrossing> + use<> {
    trace_crossings(level, from, to, true)
}

/// Finds all linedefs crossed in travel order, including nonspecial contacts.
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_engine::{LineCrossing, MapPoint, line_crossings};
///
/// let level = room::level()?;
/// let (from, to) = (MapPoint { x: 0.0, y: 0.0 }, MapPoint { x: 256.0, y: 0.0 });
/// let crossed: Vec<_> = line_crossings(&level, from, to).collect();
/// // The door, then the wall behind it.
/// let front = |line| LineCrossing { line, from_front: true };
/// assert_eq!(crossed, [front(2), front(5)]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn line_crossings(
    level: &RuntimeLevel,
    from: MapPoint,
    to: MapPoint,
) -> impl Iterator<Item = LineCrossing> + use<> {
    trace_crossings(level, from, to, false)
}

/// Lines the trace crosses with their trace fractions, in no fixed order
/// and possibly repeated.
pub(crate) fn unordered_crossings(
    level: &RuntimeLevel,
    from: MapPoint,
    to: MapPoint,
) -> impl Iterator<Item = (usize, f64)> + '_ {
    level.trace_lines(from, to).filter(move |_| from != to).filter_map(
        move |index| {
            let line = level.line(index)?;
            if point_on_front_side(from, line.start, line.end)
                == point_on_front_side(to, line.start, line.end)
            {
                return None;
            }
            trace_fraction(from, to, line.start, line.end)
                .map(|fraction| (index, fraction))
        },
    )
}

fn trace_crossings(
    level: &RuntimeLevel,
    from: MapPoint,
    to: MapPoint,
    special_only: bool,
) -> impl Iterator<Item = LineCrossing> + use<> {
    let mut hits = Vec::new();
    if from != to {
        for index in level.trace_line_candidates(from, to) {
            let Some(line) = level
                .line(index)
                .filter(|line| !special_only || line.special.is_special())
            else {
                continue;
            };
            let from_front = point_on_front_side(from, line.start, line.end);
            if from_front == point_on_front_side(to, line.start, line.end) {
                continue;
            }
            if let Some(fraction) =
                trace_fraction(from, to, line.start, line.end)
            {
                hits.push((fraction, LineCrossing { line: index, from_front }));
            }
        }
        hits.sort_unstable_by(|a, b| {
            a.0.total_cmp(&b.0).then(a.1.line.cmp(&b.1.line))
        });
    }
    hits.into_iter().map(|(_, hit)| hit)
}

/// Classic side test: a point strictly right of `start -> end` is in front;
/// a point on the line counts as behind it.
pub(crate) fn point_on_front_side(
    point: MapPoint,
    start: MapPoint,
    end: MapPoint,
) -> bool {
    (point.x - start.x) * (end.y - start.y)
        - (point.y - start.y) * (end.x - start.x)
        > 0.0
}

/// Fraction along `from -> to` where it crosses segment `start -> end`.
pub(crate) fn trace_fraction(
    from: MapPoint,
    to: MapPoint,
    start: MapPoint,
    end: MapPoint,
) -> Option<f64> {
    let trace = (to.x - from.x, to.y - from.y);
    let segment = (end.x - start.x, end.y - start.y);
    let denominator = trace.0 * segment.1 - trace.1 * segment.0;
    if denominator == 0.0 {
        return None;
    }
    let offset = (start.x - from.x, start.y - from.y);
    let along_trace =
        (offset.0 * segment.1 - offset.1 * segment.0) / denominator;
    let along_segment = (offset.0 * trace.1 - offset.1 * trace.0) / denominator;
    ((0.0..=1.0).contains(&along_trace) && (0.0..=1.0).contains(&along_segment))
        .then_some(along_trace)
}
