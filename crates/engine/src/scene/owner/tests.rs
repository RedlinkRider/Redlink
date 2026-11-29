use super::*;

#[test]
fn ids_interleave_lines_and_subsectors_and_round_trip() {
    assert_eq!(SurfaceOwner::Line(0).id(), Some(0));
    assert_eq!(SurfaceOwner::Subsector(0).id(), Some(1));
    assert_eq!(SurfaceOwner::Line(5).id(), Some(10));
    assert_eq!(SurfaceOwner::Subsector(5).id(), Some(11));
    for owner in [SurfaceOwner::Line(123), SurfaceOwner::Subsector(77)] {
        assert_eq!(SurfaceOwner::from_id(owner.id().unwrap()), owner);
    }
}

#[test]
fn ids_never_use_the_reserved_value_or_overflow() {
    let last = (u32::MAX / 2) as usize;
    assert_eq!(SurfaceOwner::Subsector(last).id(), None);
    assert_eq!(SurfaceOwner::Line(last).id(), Some(u32::MAX - 1));
    assert_eq!(SurfaceOwner::Line(usize::MAX).id(), None);
}
