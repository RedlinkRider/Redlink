use super::*;

/// Whether two segments cross at a point inside both.
fn segments_cross(
    first: (MapVertex, MapVertex),
    second: (MapVertex, MapVertex),
) -> bool {
    let turn = |(a, b): (MapVertex, MapVertex), point: MapVertex| {
        (point.x - a.x) * (b.y - a.y) - (point.y - a.y) * (b.x - a.x)
    };
    turn(first, second.0) * turn(first, second.1) < 0.0
        && turn(second, first.0) * turn(second, first.1) < 0.0
}

fn point(x: f64, y: f64) -> MapVertex {
    MapVertex { x, y }
}

/// Segments of every slope and many lengths, scattered by a fixed sequence.
fn scattered(count: usize) -> Vec<(MapVertex, MapVertex)> {
    let mut state = 12_345_u32;
    let mut next = |range: u32| {
        state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        f64::from((state >> 8) % range) - f64::from(range / 2)
    };
    (0..count)
        .map(|index| {
            let length = if index % 8 == 0 { 4000 } else { 200 };
            let start = point(next(4000), next(4000));
            let end = match index % 5 {
                0 => point(start.x, start.y + next(length)),
                1 => point(start.x + next(length), start.y),
                _ => point(start.x + next(length), start.y + next(length)),
            };
            (start, end)
        })
        .collect()
}

#[test]
fn a_line_lookup_finds_every_crossing_segment() {
    let segments = scattered(400);
    let grid = LineGrid::new(segments.iter().copied());
    let mut crossings = 0;
    for line in scattered(800).split_off(400) {
        // Also from well outside the grid.
        for line in [line, (point(-9000.0, 700.0), line.1)] {
            let found = grid.along(line.0, line.1);
            for (index, segment) in segments.iter().enumerate() {
                if segments_cross(line, *segment) {
                    crossings += 1;
                    assert!(found.contains(&index), "{line:?} {segment:?}");
                }
            }
        }
    }
    assert!(crossings > 1000);
}

#[test]
fn a_box_lookup_finds_every_segment_ending_in_it() {
    let segments = scattered(400);
    let grid = LineGrid::new(segments.iter().copied());
    for (low, high) in [
        (point(-300.0, -300.0), point(300.0, 300.0)),
        (point(-9000.0, 0.0), point(-1500.0, 9000.0)),
    ] {
        let found = grid.in_box_around([high, low]);
        assert!(found.is_sorted());
        for (index, (start, end)) in segments.iter().enumerate() {
            if [start, end].iter().any(|end| {
                (low.x..=high.x).contains(&end.x)
                    && (low.y..=high.y).contains(&end.y)
            }) {
                assert!(found.contains(&index));
            }
        }
    }
}

#[test]
fn a_small_box_lookup_leaves_out_far_segments() {
    let near = (point(0.0, 0.0), point(64.0, 0.0));
    let far = (point(4000.0, 4000.0), point(4064.0, 4000.0));
    // Its bounding box holds the point, but the segment passes far away.
    let passing = (point(0.0, 4000.0), point(4000.0, 0.0));
    let grid = LineGrid::new([near, far, passing].into_iter());
    assert_eq!(grid.in_box_around([point(8.0, 8.0)]), [0]);
}

#[test]
fn reaches_end_past_the_farthest_segment() {
    let grid =
        LineGrid::new([(point(0.0, 0.0), point(1000.0, 0.0))].into_iter());
    let reaches: Vec<_> = grid.reaches(point(0.0, 0.0)).collect();
    assert_eq!(reaches, [128.0, 256.0, 512.0, 1024.0]);
}

#[test]
fn a_grid_without_segments_finds_none() {
    let grid = LineGrid::new(std::iter::empty());
    assert!(grid.along(point(-500.0, 0.0), point(500.0, 0.0)).is_empty());
    assert!(grid.in_box_around([point(0.0, 0.0)]).is_empty());
}
