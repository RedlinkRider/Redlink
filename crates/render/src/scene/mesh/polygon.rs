//! Convex map polygons: clipping, splitting, area and cleanup.

use redlink_resources::MapVertex;

pub(super) type Boundary = (MapVertex, MapVertex);

/// A convex polygon's centroid.
pub(super) fn centroid(polygon: &[MapVertex]) -> MapVertex {
    let count = polygon.len().max(1) as f64;
    let (x, y) = polygon
        .iter()
        .fold((0.0, 0.0), |(x, y), point| (x + point.x, y + point.y));
    MapVertex { x: x / count, y: y / count }
}

/// Twice the signed area: positive counterclockwise.
pub(super) fn signed_area(polygon: &[MapVertex]) -> f64 {
    polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum()
}

/// Counterclockwise convex hull, without collinear points.
pub(super) fn convex_hull(mut points: Vec<MapVertex>) -> Vec<MapVertex> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup_by(|a, b| a.x == b.x && a.y == b.y);
    let turns_left = |chain: &[MapVertex], point: MapVertex| match chain {
        [.., o, a] => {
            (a.x - o.x) * (point.y - o.y) - (a.y - o.y) * (point.x - o.x) > 0.0
        }
        _ => true,
    };
    let half = |ordered: &mut dyn Iterator<Item = MapVertex>| {
        let mut chain: Vec<MapVertex> = Vec::new();
        for point in ordered {
            while !turns_left(&chain, point) {
                chain.pop();
            }
            chain.push(point);
        }
        chain.pop();
        chain
    };
    let mut hull = half(&mut points.iter().copied());
    hull.extend(half(&mut points.iter().rev().copied()));
    hull
}

/// The parts of `pieces` in front of any of `lines`, without empty ones,
/// which would multiply with every group of a leaf's SEGs.
pub(super) fn parts_in_front(
    pieces: &[Vec<MapVertex>],
    lines: &[Boundary],
) -> Vec<Vec<MapVertex>> {
    pieces
        .iter()
        .flat_map(|piece| front_of_any(piece, lines))
        .filter(|piece| has_area(piece))
        .collect()
}

/// The parts of `pieces` behind all of `lines`, without empty ones.
pub(super) fn parts_behind(
    pieces: &[Vec<MapVertex>],
    lines: &[Boundary],
) -> Vec<Vec<MapVertex>> {
    pieces
        .iter()
        .map(|piece| {
            let mut part = lines.iter().fold(piece.clone(), |part, (a, b)| {
                clip_polygon_to_line(&part, *a, b.x - a.x, b.y - a.y, false)
            });
            remove_coincident_vertices(&mut part);
            part
        })
        .filter(|part| has_area(part))
        .collect()
}

pub(super) fn has_area(piece: &[MapVertex]) -> bool {
    piece.len() >= 3 && polygon_area(piece) > 0.01
}

/// Splits the part of a convex polygon in front of any of `lines` into
/// disjoint convex pieces: in front of the first line, behind it and in
/// front of the second, and so on.
pub(super) fn front_of_any(
    polygon: &[MapVertex],
    lines: &[Boundary],
) -> Vec<Vec<MapVertex>> {
    let mut pieces = Vec::new();
    let mut rest = polygon.to_vec();
    for (start, end) in lines {
        let (dx, dy) = (end.x - start.x, end.y - start.y);
        let mut piece = clip_polygon_to_line(&rest, *start, dx, dy, true);
        remove_coincident_vertices(&mut piece);
        pieces.push(piece);
        rest = clip_polygon_to_line(&rest, *start, dx, dy, false);
    }
    pieces
}

/// Splits a convex polygon by the line through `start` and `end` where that
/// segment runs through it.
pub(crate) fn split_by_line(
    polygon: &[MapVertex],
    start: MapVertex,
    end: MapVertex,
) -> Vec<Vec<MapVertex>> {
    let apart = |axis: fn(&MapVertex) -> f64| {
        let (low, high) =
            (axis(&start).min(axis(&end)), axis(&start).max(axis(&end)));
        polygon.iter().all(|point| axis(point) < low)
            || polygon.iter().all(|point| axis(point) > high)
    };
    if apart(|point| point.x) || apart(|point| point.y) {
        return vec![polygon.to_vec()];
    }
    let (dx, dy) = (end.x - start.x, end.y - start.y);
    let cut = |positive| {
        let mut part = clip_polygon_to_line(polygon, start, dx, dy, positive);
        remove_coincident_vertices(&mut part);
        part
    };
    let parts = [cut(true), cut(false)];
    // The stretch of the line inside the polygon, as distances along it.
    let crosses = || {
        let along = |point: &MapVertex| {
            (point.x - start.x) * dx + (point.y - start.y) * dy
        };
        let [first, _] = &parts;
        let on_line = first.iter().filter(|point| {
            side(**point, start, dx, dy).abs() <= 1.0e-6 * dx.hypot(dy)
        });
        let (low, high) = on_line
            .map(along)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), at| {
                (low.min(at), high.max(at))
            });
        high.min(dx * dx + dy * dy) - low.max(0.0) > 1.0e-6
    };
    if parts.iter().all(|part| polygon_is_strictly_convex(part)) && crosses() {
        parts.into()
    } else {
        vec![polygon.to_vec()]
    }
}

/// Largest separation at which two boundary vertices are the same point.
const COINCIDENT_VERTEX_DISTANCE: f64 = 1.0e-6;

/// Drops boundary vertices that repeat their predecessor.
///
/// Clipping emits a vertex lying exactly on a clip line once as an inside
/// vertex and again as the crossing point, and successive clips recompute
/// the same corner with rounding differences. Enough repeats leave no three
/// consecutive vertices that turn, which makes a sound polygon look
/// degenerate.
pub(super) fn remove_coincident_vertices(polygon: &mut Vec<MapVertex>) {
    let coincident = |a: &MapVertex, b: &MapVertex| {
        (a.x - b.x).abs() <= COINCIDENT_VERTEX_DISTANCE
            && (a.y - b.y).abs() <= COINCIDENT_VERTEX_DISTANCE
    };
    polygon.dedup_by(|current, previous| coincident(current, previous));
    while polygon.len() > 1
        && polygon
            .first()
            .zip(polygon.last())
            .is_some_and(|(first, last)| coincident(first, last))
    {
        polygon.pop();
    }
}

pub(crate) fn polygon_area(polygon: &[MapVertex]) -> f64 {
    polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .take(polygon.len())
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum::<f64>()
        .abs()
}

/// Returns whether a polygon can be safely triangulated as a convex fan.
pub(crate) fn polygon_is_strictly_convex(polygon: &[MapVertex]) -> bool {
    if polygon.len() < 3
        || polygon
            .iter()
            .any(|point| !point.x.is_finite() || !point.y.is_finite())
    {
        return false;
    }
    let mut winding = None;
    for (previous, current, next) in polygon
        .iter()
        .cycle()
        .zip(polygon.iter().cycle().skip(1))
        .zip(polygon.iter().cycle().skip(2))
        .take(polygon.len())
        .map(|((previous, current), next)| (previous, current, next))
    {
        let turn = (current.x - previous.x) * (next.y - current.y)
            - (current.y - previous.y) * (next.x - current.x);
        if turn.abs() <= 0.000_001 {
            continue;
        }
        let turn_is_positive = turn.is_sign_positive();
        if winding.is_some_and(|expected| expected != turn_is_positive) {
            return false;
        }
        winding = Some(turn_is_positive);
    }
    winding.is_some() && polygon_area(polygon) > 0.01
}

pub(super) fn clip_polygon_to_line(
    polygon: &[MapVertex],
    origin: MapVertex,
    dx: f64,
    dy: f64,
    positive: bool,
) -> Vec<MapVertex> {
    if dx == 0.0 && dy == 0.0 {
        return polygon.to_vec();
    }
    let mut result = Vec::new();
    for (current, next) in
        polygon.iter().zip(polygon.iter().cycle().skip(1)).take(polygon.len())
    {
        let current_side = side(*current, origin, dx, dy);
        let next_side = side(*next, origin, dx, dy);
        let current_inside = inside(current_side, positive);
        let next_inside = inside(next_side, positive);
        // Preserve the input boundary order. The next clipping pass treats
        // adjacent output vertices as an edge, so emitting the intersection
        // before an inside vertex would create a crossed polygon.
        if current_inside {
            result.push(*current);
        }
        if current_inside != next_inside {
            let amount = current_side / (current_side - next_side);
            result.push(MapVertex {
                x: current.x + (next.x - current.x) * amount,
                y: current.y + (next.y - current.y) * amount,
            });
        }
    }
    result
}

fn inside(value: f64, positive: bool) -> bool {
    if positive { value >= 0.0 } else { value <= 0.0 }
}

pub(super) fn side(
    point: MapVertex,
    origin: MapVertex,
    dx: f64,
    dy: f64,
) -> f64 {
    (point.x - origin.x) * dy - (point.y - origin.y) * dx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipping_through_vertices_repeats_them_until_cleaned() {
        let square = vec![
            MapVertex { x: 0.0, y: 0.0 },
            MapVertex { x: 64.0, y: 0.0 },
            MapVertex { x: 64.0, y: 64.0 },
            MapVertex { x: 0.0, y: 64.0 },
        ];
        // The diagonal passes exactly through two corners.
        let mut clipped = clip_polygon_to_line(
            &square,
            MapVertex { x: 0.0, y: 0.0 },
            64.0,
            64.0,
            true,
        );
        assert_eq!(clipped.len(), 5);

        remove_coincident_vertices(&mut clipped);

        assert_eq!(clipped, [square[0], square[1], square[2]]);
    }

    #[test]
    fn repeated_vertices_do_not_invalidate_a_convex_cell() {
        // With every corner repeated, no three consecutive vertices turn.
        let corners = [
            MapVertex { x: 96.0, y: -32.0 },
            MapVertex { x: 96.0, y: 136.0 },
            MapVertex { x: 0.0, y: 160.0 },
        ];
        let mut polygon: Vec<_> =
            corners.iter().flat_map(|corner| [*corner, *corner]).collect();
        assert!(!polygon_is_strictly_convex(&polygon));

        remove_coincident_vertices(&mut polygon);

        assert_eq!(polygon, corners);
        assert!(polygon_is_strictly_convex(&polygon));
    }

    #[test]
    fn coincident_vertex_removal_wraps_and_keeps_distinct_corners() {
        let mut polygon = vec![
            MapVertex { x: 0.0, y: 0.0 },
            MapVertex { x: 64.0, y: 0.0 },
            MapVertex { x: 64.0, y: 1.0e-9 },
            MapVertex { x: 64.0, y: 64.0 },
            MapVertex { x: 1.0e-9, y: 0.0 },
        ];
        remove_coincident_vertices(&mut polygon);
        assert_eq!(
            polygon,
            [
                MapVertex { x: 0.0, y: 0.0 },
                MapVertex { x: 64.0, y: 0.0 },
                MapVertex { x: 64.0, y: 64.0 },
            ]
        );
    }

    #[test]
    fn cutting_a_leaf_many_times_leaves_no_empty_pieces() {
        let point = |x, y| MapVertex { x, y };
        let cell = vec![
            point(0.0, 0.0),
            point(0.0, 64.0),
            point(64.0, 64.0),
            point(64.0, 0.0),
        ];
        // The whole cell lies in front of the first line, none of it behind.
        let wall = (point(-8.0, 0.0), point(-8.0, 64.0));
        let mut pieces = vec![cell.clone()];
        for _ in 0..20 {
            pieces = parts_in_front(&pieces, &[wall, wall]);
            assert_eq!(pieces, std::slice::from_ref(&cell));
        }
    }
}
