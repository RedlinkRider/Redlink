use super::{MapLinedef, MapSeg, MapSidedef, resolve_base_subsector_sector};

fn sidedef(sector: usize) -> MapSidedef {
    MapSidedef {
        sector,
        x_offset: 0,
        y_offset: 0,
        upper: None,
        lower: None,
        middle: None,
    }
}

fn linedef(front: Option<usize>, back: Option<usize>) -> MapLinedef {
    MapLinedef { start: 0, end: 1, front, back, flags: 0, special: 0, tag: 0 }
}

fn seg(linedef: Option<usize>, direction: u16) -> MapSeg {
    MapSeg { start: 0, end: 1, linedef, direction }
}

#[test]
fn base_subsector_sector_uses_first_resolvable_seg_in_source_order() {
    let lines = [linedef(Some(0), None), linedef(Some(1), None)];
    let sidedefs = [sidedef(4), sidedef(7)];

    assert_eq!(
        resolve_base_subsector_sector(
            &[seg(Some(0), 0), seg(Some(0), 0)],
            &lines,
            &sidedefs
        ),
        Some((4, false))
    );

    // Minisegs, invalid linedef references, and sides absent for the seg
    // direction do not decide the base sector.
    let run = [
        seg(None, 0),
        seg(Some(8), 0),
        seg(Some(0), 1),
        seg(Some(1), 0),
        seg(Some(0), 0),
    ];
    assert_eq!(
        resolve_base_subsector_sector(&run, &lines, &sidedefs),
        Some((7, true))
    );

    // Reversing the resolvable seg order changes the base, but still records
    // the disagreement; resolution does not sort by line or sector index.
    let reversed = [seg(Some(0), 0), seg(Some(1), 0)];
    assert_eq!(
        resolve_base_subsector_sector(&reversed, &lines, &sidedefs),
        Some((4, true))
    );
    assert_eq!(
        resolve_base_subsector_sector(&[seg(None, 0)], &lines, &sidedefs),
        None
    );
    assert_eq!(
        resolve_base_subsector_sector(
            &[seg(None, 0), seg(Some(8), 0), seg(Some(0), 1)],
            &lines,
            &sidedefs
        ),
        None
    );
}
