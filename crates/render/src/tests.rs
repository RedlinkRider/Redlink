use super::*;

#[test]
fn zero_sized_surfaces_are_not_renderable() {
    assert!(!SurfaceSize::new(0, 720).is_renderable());
    assert!(!SurfaceSize::new(1280, 0).is_renderable());
}

#[test]
fn positive_surface_dimensions_are_renderable() {
    assert!(SurfaceSize::new(1280, 720).is_renderable());
}
