//! Arithmetic on convex polygons in map coordinates, counterclockwise.

use redlink_definitions::MapVertex;

pub(super) type Polygon = Vec<MapVertex>;

/// Narrowest gap that counts, in map units. Rounding leaves thinner ones
/// between leaves.
const MIN_GAP_WIDTH: f64 = 0.5;

/// An upright rectangle around some points.
#[derive(Clone, Copy, Debug)]
pub(super) struct Bounds {
    min: MapVertex,
    max: MapVertex,
}

impl Bounds {
    pub(super) fn of(points: &[MapVertex]) -> Option<Self> {
        let first = *points.first()?;
        Some(points.iter().fold(
            Self { min: first, max: first },
            |bounds, at| Self {
                min: MapVertex {
                    x: bounds.min.x.min(at.x),
                    y: bounds.min.y.min(at.y),
                },
                max: MapVertex {
                    x: bounds.max.x.max(at.x),
                    y: bounds.max.y.max(at.y),
                },
            },
        ))
    }

    /// Its corners, counterclockwise.
    pub(super) fn corners(self) -> Polygon {
        let Self { min, max } = self;
        vec![
            min,
            MapVertex { x: max.x, y: min.y },
            max,
            MapVertex { x: min.x, y: max.y },
        ]
    }

    pub(super) fn overlaps(self, other: Self) -> bool {
        self.min.x < other.max.x
            && other.min.x < self.max.x
            && self.min.y < other.max.y
            && other.min.y < self.max.y
    }
}

/// Twice the area of a polygon: positive counterclockwise.
pub(super) fn doubled_area(polygon: &[MapVertex]) -> f64 {
    polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum()
}

pub(super) fn centroid(polygon: &[MapVertex]) -> MapVertex {
    let count = polygon.len().max(1) as f64;
    let sum = |axis: fn(&MapVertex) -> f64| {
        polygon.iter().map(axis).sum::<f64>() / count
    };
    MapVertex { x: sum(|point| point.x), y: sum(|point| point.y) }
}

/// The part of a convex polygon to the left of the line from `start` to
/// `end`, seen along it.
pub(super) fn left_of(
    polygon: &[MapVertex],
    start: MapVertex,
    end: MapVertex,
) -> Polygon {
    let distance = |point: &MapVertex| {
        (end.x - start.x) * (point.y - start.y)
            - (end.y - start.y) * (point.x - start.x)
    };
    let mut part = Vec::with_capacity(polygon.len() + 1);
    for (a, b) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
        let (from, to) = (distance(a), distance(b));
        if from >= 0.0 {
            part.push(*a);
        }
        if (from > 0.0 && to < 0.0) || (from < 0.0 && to > 0.0) {
            let along = from / (from - to);
            part.push(MapVertex {
                x: a.x + (b.x - a.x) * along,
                y: a.y + (b.y - a.y) * along,
            });
        }
    }
    part
}

/// What is left of convex `parts` without a counterclockwise `triangle`.
pub(super) fn without(
    parts: Vec<Polygon>,
    triangle: &[MapVertex],
) -> Vec<Polygon> {
    let edges = || triangle.iter().zip(triangle.iter().cycle().skip(1));
    let mut left = Vec::with_capacity(parts.len());
    for part in parts {
        let shared =
            edges().fold(part.clone(), |rest, (a, b)| left_of(&rest, *a, *b));
        if doubled_area(&shared) <= 0.0 {
            left.push(part);
            continue;
        }
        let mut rest = part;
        for (a, b) in edges() {
            left.push(left_of(&rest, *b, *a));
            rest = left_of(&rest, *a, *b);
        }
    }
    left.retain(|part| doubled_area(part) > 0.0);
    left
}

/// Splits the convex `parts` that a wall runs through along its line.
pub(super) fn split_by_wall(
    parts: Vec<Polygon>,
    start: MapVertex,
    end: MapVertex,
) -> Vec<Polygon> {
    let wall = Bounds::of(&[start, end]);
    parts
        .into_iter()
        .flat_map(|part| {
            let apart = Bounds::of(&part).zip(wall).is_none_or(|(a, b)| {
                a.max.x < b.min.x
                    || b.max.x < a.min.x
                    || a.max.y < b.min.y
                    || b.max.y < a.min.y
            });
            if apart {
                return vec![part];
            }
            let mut halves =
                vec![left_of(&part, start, end), left_of(&part, end, start)];
            halves.retain(|half| doubled_area(half) > 0.0);
            halves
        })
        .collect()
}

/// The parts that are not mere rounding.
pub(super) fn wide_enough(mut parts: Vec<Polygon>) -> Vec<Polygon> {
    parts.retain(|part| {
        let around: f64 = part
            .iter()
            .zip(part.iter().cycle().skip(1))
            .map(|(a, b)| (b.x - a.x).hypot(b.y - a.y))
            .sum();
        // A long strip's area is half its outline times its width. A point
        // has no outline, but rounding may give it an area.
        doubled_area(part) > MIN_GAP_WIDTH * around.max(1.0)
    });
    parts
}
