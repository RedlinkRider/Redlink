use super::*;

fn side(sector: usize) -> MapSidedef {
    MapSidedef {
        sector,
        x_offset: 0,
        y_offset: 0,
        upper: None,
        lower: None,
        middle: None,
    }
}

fn line(
    start: usize,
    end: usize,
    front: usize,
    back: Option<usize>,
) -> MapLinedef {
    MapLinedef {
        start,
        end,
        front: Some(front),
        back,
        flags: 0,
        special: 0,
        tag: 0,
    }
}

#[test]
fn self_referencing_leaf_uses_the_enclosing_sector() {
    let vertices = [
        MapVertex { x: 0.0, y: 0.0 },
        MapVertex { x: 0.0, y: 64.0 },
        MapVertex { x: 64.0, y: 64.0 },
        MapVertex { x: 64.0, y: 0.0 },
        MapVertex { x: 16.0, y: 32.0 },
        MapVertex { x: 48.0, y: 32.0 },
    ];
    let sides = [side(2), side(948), side(3)];
    let mut lines = [
        line(0, 1, 0, None),
        line(1, 2, 0, None),
        line(2, 3, 0, None),
        line(3, 0, 0, None),
        line(4, 5, 1, Some(1)),
    ];
    let polygon = [
        MapVertex { x: 16.0, y: 32.0 },
        MapVertex { x: 48.0, y: 32.0 },
        MapVertex { x: 32.0, y: 48.0 },
    ];
    let fake = MapSeg { start: 4, end: 5, linedef: Some(4), direction: 0 };
    let boundaries = Boundaries::new(&lines, &sides, &vertices);
    assert_eq!(
        boundaries.for_self_referencing_leaf(&[fake], &polygon),
        Some(2)
    );

    let wall = MapSeg { start: 0, end: 1, linedef: Some(0), direction: 0 };
    assert_eq!(
        boundaries.for_self_referencing_leaf(&[fake, wall], &polygon),
        None
    );

    lines[2] = line(2, 3, 2, None);
    let boundaries = Boundaries::new(&lines, &sides, &vertices);
    assert_eq!(boundaries.for_self_referencing_leaf(&[fake], &polygon), None);
}
