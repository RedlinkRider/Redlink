use super::super::leaves::outside_void;
use super::super::polygon::polygon_area;
use super::*;

const YARD: usize = 0;
const TOWER: usize = 1;

/// A 1024-unit square yard around a 64-unit square tower, whose inside is a
/// sector of its own or, when `hollow`, the void.
fn yard(hollow: bool) -> SectorLines {
    let square = |low: f64, high: f64| {
        [(low, low), (low, high), (high, high), (high, low)]
            .map(|(x, y)| MapVertex { x, y })
    };
    let vertices = [square(0.0, 1024.0), square(480.0, 544.0)].concat();
    let sides = [YARD, TOWER].map(|sector| MapSidedef {
        sector,
        x_offset: 0,
        y_offset: 0,
        upper: None,
        lower: None,
        middle: None,
    });
    let line = |start, end, back| MapLinedef {
        start,
        end,
        front: Some(YARD),
        back,
        flags: 0,
        special: 0,
        tag: 0,
    };
    let tower = (!hollow).then_some(TOWER);
    let lines = [
        line(0, 1, None),
        line(1, 2, None),
        line(2, 3, None),
        line(3, 0, None),
        line(5, 4, tower),
        line(6, 5, tower),
        line(7, 6, tower),
        line(4, 7, tower),
    ];
    SectorLines::new(&lines, &sides, &vertices)
}

#[test]
fn a_point_is_in_the_sector_its_surroundings_face() {
    let at = |x, y| yard(false).surrounding(MapVertex { x, y });
    assert_eq!(at(512.0, 512.0), Some(TOWER));
    assert_eq!(at(100.0, 900.0), Some(YARD));
    // Beside the tower, in line with its wall, past its corner.
    assert_eq!(at(479.0, 600.0), Some(YARD));
    assert_eq!(at(480.0, 546.0), Some(YARD));
}

#[test]
fn the_void_has_no_sector() {
    let at = |x, y| yard(true).surrounding(MapVertex { x, y });
    assert_eq!(at(512.0, 512.0), None);
    assert_eq!(at(-64.0, 512.0), None);
    assert_eq!(at(470.0, 512.0), Some(YARD));
}

#[test]
fn a_plane_is_cut_where_it_leaves_the_map() {
    let area = |hollow, (left, bottom), (right, top)| {
        let corners =
            [(left, bottom), (left, top), (right, top), (right, bottom)]
                .map(|(x, y)| MapVertex { x, y });
        outside_void(corners.to_vec(), &yard(hollow))
            .iter()
            .map(|part| polygon_area(part) / 2.0)
            .sum::<f64>()
    };
    let (low, high) = ((400.0, 500.0), (700.0, 524.0));
    assert_eq!(area(false, low, high), 300.0 * 24.0);
    assert_eq!(area(true, low, high), (300.0 - 64.0) * 24.0);
    assert_eq!(area(true, (490.0, 490.0), (530.0, 530.0)), 0.0);
    // A strip one unit wide behind a wall stays, to cover the wall's foot.
    assert_eq!(area(true, (400.0, 500.0), (481.0, 524.0)), 81.0 * 24.0);
}
