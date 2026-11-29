use super::*;

#[test]
fn visibility_shader_is_valid_wgsl() {
    use wgpu::naga::{front::wgsl, valid};
    let module = wgsl::parse_str(include_str!("../visibility.wgsl")).unwrap();
    valid::Validator::new(
        valid::ValidationFlags::all(),
        valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
}

#[test]
fn bitset_words_cover_the_largest_surface_id() {
    assert_eq!(surface_words([None, None].into_iter()).unwrap(), 0);
    assert_eq!(surface_words([Some(0), None].into_iter()).unwrap(), 1);
    assert_eq!(surface_words([Some(31)].into_iter()).unwrap(), 1);
    assert_eq!(surface_words([Some(32), Some(3)].into_iter()).unwrap(), 2);
}

#[test]
fn the_cleared_id_is_reserved() {
    assert!(matches!(
        surface_words([Some(1), Some(NO_SURFACE)].into_iter()),
        Err(RenderError::InvalidSurfaceId)
    ));
}

#[test]
fn readback_words_are_little_endian() {
    let mut words = vec![7];
    decode_words(&[1, 0, 0, 0, 0, 0, 0, 0x80], &mut words);
    assert_eq!(words, [1, 0x8000_0000]);
}
