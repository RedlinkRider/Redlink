use glam::Vec3;
use redlink_render::mesh::{
    HeightLimit, SurfaceKind, TextureScroll, VertexHeight, VertexLight,
};

use super::*;

const LOW: usize = 0;
const HIGH: usize = 1;

/// A wall between two planes of a map with one line, seen from its front.
#[derive(Clone, Copy)]
struct Wall {
    /// Where it starts and ends along the line.
    ends: [f32; 2],
    bottom: (usize, PlaneKind),
    top: (usize, PlaneKind),
    from_back: bool,
}

const LOWER: Wall = Wall {
    ends: [0.0, 128.0],
    bottom: (LOW, PlaneKind::Floor),
    top: (HIGH, PlaneKind::Floor),
    from_back: false,
};
const UPPER: Wall = Wall {
    bottom: (HIGH, PlaneKind::Ceiling),
    top: (LOW, PlaneKind::Ceiling),
    ..LOWER
};
/// From floor to ceiling.
const SOLID: Wall = Wall { top: (LOW, PlaneKind::Ceiling), ..LOWER };

fn name(name: &str) -> LumpName {
    LumpName::parse(name).unwrap()
}

/// A line of 128 units between a room from 0 to 128 in front and a smaller
/// opening from 32 to 96 behind, with every texture.
fn step() -> WallMap {
    let sidedef = |sector| MapSidedef {
        sector,
        x_offset: 0,
        y_offset: 0,
        upper: Some(name("WALL")),
        lower: Some(name("WALL")),
        middle: None,
    };
    let sector = |floor_height, ceiling_height| MapSector {
        floor_height,
        ceiling_height,
        floor_flat: Some(name("FLAT")),
        ceiling_flat: Some(name("FLAT")),
        light_level: 160,
        special: 0,
        tag: 0,
    };
    let seg = |start, end, direction| MapSeg {
        start,
        end,
        linedef: Some(0),
        direction,
    };
    WallMap {
        vertices: [0.0, 128.0].map(|y| MapVertex { x: 0.0, y }).to_vec(),
        linedefs: vec![MapLinedef {
            start: 0,
            end: 1,
            front: Some(0),
            back: Some(1),
            flags: TWO_SIDED,
            special: 0,
            tag: 0,
        }],
        sidedefs: vec![sidedef(LOW), sidedef(HIGH)],
        sectors: vec![sector(0, 128), sector(32, 96)],
        segs: vec![seg(0, 1, 0), seg(1, 0, 1)],
        moving: BTreeSet::new(),
        water: BTreeMap::new(),
    }
}

fn audit(map: &WallMap, walls: &[Wall]) -> Vec<WallFinding> {
    let heights = [0.0, 128.0, 32.0, 96.0];
    let (mut vertices, mut indices) = (Vec::new(), Vec::new());
    for wall in walls {
        let first = u32::try_from(vertices.len()).unwrap();
        let [mut left, mut right] = wall.ends;
        if wall.from_back {
            (left, right) = (right, left);
        }
        for (along, (sector, kind)) in [
            (left, wall.bottom),
            (right, wall.bottom),
            (right, wall.top),
            (left, wall.top),
        ] {
            let plane = ScenePlane { sector, kind };
            let y = heights[plane.height_index()];
            vertices.push(SceneVertex {
                position: Vec3::new(0.0, y, -along),
                uv: [0.0; 2],
                scroll: TextureScroll::default(),
                height: VertexHeight { plane, limit: HeightLimit::None },
                texture_anchor: None,
                masked: None,
                light: VertexLight {
                    sector: LOW,
                    colormap: None,
                    surface: SurfaceKind::Wall,
                },
                owner: SurfaceOwner::Line(0),
            });
        }
        indices.extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
    }
    let height = |texture| (texture == name("WALL")).then_some(64.0);
    map.audit((&vertices, &indices), height, |_| {}).findings
}

fn found(findings: &[WallFinding]) -> Vec<(usize, Part, bool, Reason)> {
    findings
        .iter()
        .map(|found| (found.side, found.part, found.moved, found.reason))
        .collect()
}

#[test]
fn a_complete_step_has_no_findings() {
    assert_eq!(audit(&step(), &[LOWER, UPPER]), []);
}

#[test]
fn a_lost_part_is_unexplained() {
    let findings = audit(&step(), &[UPPER]);
    assert_eq!(
        found(&findings),
        [(0, Part::Lower, false, Reason::Unexplained)]
    );
    assert_eq!(findings[0].area, 128.0 * 32.0);
    assert_eq!(findings[0].at, (MapVertex { x: 0.0, y: 64.0 }, 16.0));
}

#[test]
fn a_part_must_span_its_segs_only() {
    let half = Wall { ends: [0.0, 64.0], ..LOWER };
    let mut map = step();
    let findings = audit(&map, &[half, UPPER]);
    assert_eq!(findings[0].area, 64.0 * 32.0);
    assert_eq!(findings[0].at, (MapVertex { x: 0.0, y: 96.0 }, 16.0));

    map.vertices.push(MapVertex { x: 0.0, y: 64.0 });
    map.segs[0].end = 2;
    assert_eq!(audit(&map, &[half, UPPER]), []);
}

#[test]
fn a_wall_that_shows_its_back_counts_as_lost() {
    let back = Wall { from_back: true, ..LOWER };
    assert_eq!(
        found(&audit(&step(), &[back, UPPER])),
        [(0, Part::Lower, false, Reason::Unexplained)]
    );
}

#[test]
fn an_undefined_texture_explains_a_lost_part() {
    let mut map = step();
    map.sidedefs[0].lower = Some(name("UNKNOWN"));
    map.sidedefs[0].upper = None;
    assert_eq!(
        found(&audit(&map, &[])),
        [
            (0, Part::Lower, false, Reason::NoTexture),
            (0, Part::Upper, false, Reason::NoTexture)
        ]
    );
}

#[test]
fn sky_on_both_sides_needs_no_upper_part() {
    let mut map = step();
    map.sectors[LOW].ceiling_flat = Some(name(SKY_FLAT));
    assert_eq!(audit(&map, &[LOWER]).len(), 1);
    map.sectors[HIGH].ceiling_flat = Some(name(SKY_FLAT));
    assert_eq!(audit(&map, &[LOWER]), []);
}

#[test]
fn a_line_without_the_two_sided_flag_is_solid() {
    let mut map = step();
    map.linedefs[0].flags = 0;
    map.sidedefs[0].middle = Some(name("WALL"));
    map.segs.truncate(1);
    assert_eq!(audit(&map, &[SOLID]), []);
    assert_eq!(
        found(&audit(&map, &[LOWER, UPPER])),
        [(0, Part::Middle, false, Reason::Unexplained)]
    );
}

#[test]
fn a_masked_middle_is_needed_once_in_the_opening() {
    let mut map = step();
    map.sidedefs[0].middle = Some(name("WALL"));
    map.sidedefs[0].y_offset = -16;
    let findings = audit(&map, &[LOWER, UPPER]);
    assert_eq!(
        found(&findings),
        [(0, Part::Middle, false, Reason::Unexplained)]
    );
    // It hangs from 80 down to 16, and the opening starts at 32.
    assert_eq!(findings[0].area, 128.0 * 48.0);
}

#[test]
fn a_wall_that_a_moving_sector_uncovers_is_needed() {
    let mut map = step();
    map.sectors[HIGH] = map.sectors[LOW];
    assert_eq!(audit(&map, &[]), []);

    map.moving.insert(HIGH);
    let lost = |side, part| (side, part, true, Reason::Unexplained);
    assert_eq!(
        found(&audit(&map, &[])),
        [
            lost(0, Part::Lower),
            lost(0, Part::Upper),
            lost(1, Part::Lower),
            lost(1, Part::Upper)
        ]
    );
}

#[test]
fn deep_water_takes_the_heights_of_its_control_sector() {
    let mut map = step();
    // In front of the line the water stands 16 units high.
    let control = map.sectors.len();
    map.sectors.push(MapSector { floor_height: 16, ..map.sectors[LOW] });
    map.water.insert(LOW, control);

    let findings = audit(&map, &[UPPER]);
    assert_eq!(
        found(&findings),
        [(0, Part::Lower, false, Reason::Unexplained)]
    );
    assert_eq!(findings[0].area, 128.0 * 16.0);

    // Water that moves uncovers more of the step.
    map.moving.insert(control);
    assert!(audit(&map, &[UPPER]).iter().any(|found| found.moved));
}
