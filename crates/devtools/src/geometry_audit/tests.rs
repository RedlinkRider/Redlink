use super::*;

const fn at(x: f64, y: f64) -> MapVertex {
    MapVertex { x, y }
}

const CORNERS: [MapVertex; 4] =
    [at(0.0, 0.0), at(128.0, 0.0), at(128.0, 64.0), at(0.0, 64.0)];

/// A node that splits the room at X 64: the right half is subsector 0.
fn split() -> [MapNode; 1] {
    [MapNode {
        x: 64,
        y: 0,
        dx: 0,
        dy: 64,
        right: MapNodeChild::Subsector(0),
        left: MapNodeChild::Subsector(1),
    }]
}

fn half(subsector: usize, kind: PlaneKind, left: f64) -> [PlaneTriangle; 2] {
    let [a, b, c, d] = [
        at(left, 0.0),
        at(left + 64.0, 0.0),
        at(left + 64.0, 64.0),
        at(left, 64.0),
    ];
    [vec![a, b, c], vec![a, c, d]].map(|corners| PlaneTriangle {
        subsector,
        kind,
        corners,
    })
}

/// Every plane of the two halves.
fn whole_room() -> Vec<PlaneTriangle> {
    [PlaneKind::Floor, PlaneKind::Ceiling]
        .into_iter()
        .flat_map(|kind| [half(0, kind, 64.0), half(1, kind, 0.0)])
        .flatten()
        .collect()
}

fn audit(triangles: &[PlaneTriangle]) -> Vec<Finding> {
    let cells = leaf_cells(&split(), &CORNERS, 2);
    audit_planes(&cells, &[], triangles, |_| false)
}

fn reasons(findings: &[Finding]) -> Vec<(usize, PlaneKind, Reason)> {
    findings
        .iter()
        .map(|found| (found.subsector, found.kind, found.reason))
        .collect()
}

#[test]
fn a_complete_room_has_no_findings() {
    assert_eq!(audit(&whole_room()), []);
}

#[test]
fn a_lost_triangle_is_unexplained() {
    let mut triangles = whole_room();
    let lost = triangles.remove(0);

    let findings = audit(&triangles);

    assert_eq!(
        reasons(&findings),
        [(lost.subsector, lost.kind, Reason::Unexplained)]
    );
    assert_eq!(findings[0].area, 64.0 * 64.0 / 2.0);
}

#[test]
fn a_lost_plane_is_unexplained_although_the_other_plane_is_there() {
    let mut triangles = whole_room();
    triangles.retain(|triangle| {
        (triangle.subsector, triangle.kind) != (1, PlaneKind::Ceiling)
    });
    assert_eq!(
        reasons(&audit(&triangles)),
        [(1, PlaneKind::Ceiling, Reason::Unexplained)]
    );
}

#[test]
fn a_neighbour_may_cover_a_subsector() {
    let mut triangles = whole_room();
    for triangle in &mut triangles {
        triangle.subsector = 0;
    }
    assert_eq!(
        reasons(&audit(&triangles)),
        [
            (1, PlaneKind::Floor, Reason::CoveredByOthers),
            (1, PlaneKind::Ceiling, Reason::CoveredByOthers)
        ]
    );
}

#[test]
fn only_the_part_outside_the_map_needs_no_plane() {
    let cells = leaf_cells(&split(), &CORNERS, 2);
    let mut triangles = whole_room();
    triangles.retain(|triangle| triangle.subsector == 1);

    let behind = |x: f64| move |point: MapVertex| point.x > x;
    let findings = audit_planes(&cells, &[], &triangles, behind(64.0));
    assert!(findings.iter().all(|found| found.reason == Reason::OutsideMap));
    assert_eq!(findings.len(), 2);

    let wall = [at(96.0, 0.0), at(96.0, 64.0)];
    let findings = audit_planes(&cells, &[wall], &triangles, behind(96.0));
    assert!(findings.iter().all(|found| found.reason == Reason::Unexplained));
    assert_eq!(findings[0].area, 32.0 * 64.0);
    assert_eq!(findings[0].at, Some(at(80.0, 32.0)));
}

#[test]
fn a_subsector_without_nodes_or_room_is_explained() {
    let cells = leaf_cells(&split(), &CORNERS, 3);
    let findings = audit_planes(&cells, &[], &whole_room(), |_| false);
    assert!(findings.iter().all(
        |found| found.subsector == 2 && found.reason == Reason::Unreachable
    ));

    let sliver = vec![at(0.0, 0.0), at(64.0, 0.0), at(64.0, 0.1)];
    let findings = audit_planes(&[Some(sliver)], &[], &[], |_| false);
    assert!(findings.iter().all(|found| found.reason == Reason::NoArea));
    assert_eq!(findings.len(), 2);
}

#[test]
fn nodes_that_form_a_cycle_end() {
    let mut nodes = split();
    nodes[0].left = MapNodeChild::Node(0);
    let cells = leaf_cells(&nodes, &CORNERS, 2);
    assert!(cells[0].is_some() && cells[1].is_none());
}

#[test]
fn a_sector_without_a_flat_explains_a_lost_plane() {
    let mut triangles = whole_room();
    triangles.retain(|triangle| triangle.subsector == 1);
    let mut findings = audit(&triangles);
    let flat = LumpName::parse("FLAT").ok();

    explain_missing_flats(&mut findings, &[Some([None, flat]), None]);

    assert_eq!(
        reasons(&findings),
        [
            (0, PlaneKind::Floor, Reason::NoFlat),
            (0, PlaneKind::Ceiling, Reason::Unexplained)
        ]
    );
}
