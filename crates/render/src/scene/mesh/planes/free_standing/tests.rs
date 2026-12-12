use super::*;

const ROOM: usize = 0;
const NEAR: usize = 1;
const FAR: usize = 2;

fn line(start: usize, end: usize, front: usize, two_sided: bool) -> MapLinedef {
    MapLinedef {
        start,
        end,
        front: Some(front),
        back: two_sided.then_some(FAR),
        flags: 0,
        special: 0,
        tag: 0,
    }
}

fn sector(floor_height: i32, ceiling_height: i32) -> MapSector {
    MapSector {
        floor_height,
        ceiling_height,
        floor_flat: None,
        ceiling_flat: None,
        light_level: 160,
        special: 0,
        tag: 0,
    }
}

/// What shows in the west half of a 128-unit room split by a line that
/// touches no wall, whose near side names `near`.
fn shown(
    near: usize,
    heights: [(i32, i32); 2],
    moving: &[usize],
) -> Option<ShownPlanes> {
    let vertex = |x, y| MapVertex { x, y };
    let vertices = [
        vertex(0.0, 0.0),
        vertex(0.0, 128.0),
        vertex(128.0, 128.0),
        vertex(128.0, 0.0),
        vertex(64.0, 127.0),
        vertex(64.0, 1.0),
    ];
    let sides = [ROOM, NEAR, FAR].map(|sector| MapSidedef {
        sector,
        x_offset: 0,
        y_offset: 0,
        upper: None,
        lower: None,
        middle: None,
    });
    let lines = [
        line(0, 1, ROOM, false),
        line(1, 2, ROOM, false),
        line(2, 3, ROOM, false),
        line(3, 0, ROOM, false),
        line(4, 5, near, true),
    ];
    let [room, field] = heights.map(|(floor, ceiling)| sector(floor, ceiling));
    let sectors = [room, field, field];
    let piece = vec![
        vertex(0.0, 0.0),
        vertex(64.0, 0.0),
        vertex(64.0, 128.0),
        vertex(0.0, 128.0),
    ];
    let moving = moving.iter().copied().collect();
    let sector_lines = SectorLines::new(&lines, &sides, &vertices);
    let parts =
        FreeStandingLines::new(&lines, &sides, &vertices, &sector_lines)
            .surrounded_parts(4, near, &[piece], &sectors, &moving)?;
    assert_eq!(parts.len(), 1);
    parts.into_iter().next()?.1
}

fn planes(floor: bool, ceiling: bool) -> Option<ShownPlanes> {
    Some(ShownPlanes { sector: ROOM, floor, ceiling, step: None })
}

#[test]
fn the_room_shows_past_planes_of_a_free_standing_line() {
    let floor_above = [(0, 128), (127, 128)];
    assert_eq!(shown(NEAR, floor_above, &[]), planes(true, false));
    let ceiling_below = [(0, 128), (0, 1)];
    assert_eq!(shown(NEAR, ceiling_below, &[]), planes(false, true));
}

#[test]
fn planes_at_one_height_show_only_where_one_can_move() {
    let level = [(0, 128), (0, 128)];
    assert_eq!(shown(NEAR, level, &[]), None);
    assert_eq!(shown(NEAR, level, &[NEAR]), planes(true, true));
}

#[test]
fn the_room_does_not_cover_a_pit_or_a_raised_ceiling() {
    assert_eq!(shown(NEAR, [(0, 128), (-64, 256)], &[NEAR]), None);
}

#[test]
fn a_line_naming_its_room_changes_nothing() {
    assert_eq!(shown(ROOM, [(0, 128), (127, 128)], &[]), None);
}

#[test]
fn a_leaf_reaching_past_its_room_is_split_at_the_wall() {
    let vertex = |x, y| MapVertex { x, y };
    let square = [
        vertex(0.0, 0.0),
        vertex(64.0, 0.0),
        vertex(64.0, 64.0),
        vertex(0.0, 64.0),
    ];
    let split = |start, end| split_by_line(&square, start, end).len();
    assert_eq!(split(vertex(8.0, 0.0), vertex(8.0, 64.0)), 2);
    assert_eq!(split(vertex(8.0, 80.0), vertex(8.0, 96.0)), 1);
    assert_eq!(split(vertex(0.0, 0.0), vertex(0.0, 64.0)), 1);
}
