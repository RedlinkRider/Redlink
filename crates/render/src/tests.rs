use super::*;
use crate::image::{Viewport, aspect_fit_viewport};
use crate::surface::presents_unpaced;

#[test]
fn zero_sized_surfaces_are_not_renderable() {
    assert!(!SurfaceSize::new(0, 720).is_renderable());
    assert!(!SurfaceSize::new(1280, 0).is_renderable());
}

#[test]
fn positive_surface_dimensions_are_renderable() {
    assert!(SurfaceSize::new(1280, 720).is_renderable());
}

#[test]
fn surface_fits_the_device_limit_without_distorting_the_aspect() {
    let fit = |width, height| SurfaceSize::new(width, height).fit_device(2048);
    assert_eq!(fit(2560, 1440), SurfaceSize::new(2048, 1152));
    assert_eq!(fit(1440, 2560), SurfaceSize::new(1152, 2048));
    assert_eq!(fit(1280, 720), SurfaceSize::new(1280, 720));
    assert_eq!(fit(u32::MAX, 1), SurfaceSize::new(2048, 1));
    assert_eq!(fit(0, 2560), SurfaceSize::new(0, 2560));
}

#[test]
fn aspect_fit_letterboxes_a_wide_surface() {
    assert_eq!(
        aspect_fit_viewport(
            SurfaceSize::new(1280, 720),
            SurfaceSize::new(320, 200)
        ),
        Some(Viewport { x: 64, y: 0, width: 1152, height: 720 })
    );
}

#[test]
fn aspect_fit_letterboxes_a_tall_surface() {
    assert_eq!(
        aspect_fit_viewport(
            SurfaceSize::new(800, 800),
            SurfaceSize::new(320, 200)
        ),
        Some(Viewport { x: 0, y: 150, width: 800, height: 500 })
    );
}

#[test]
fn aspect_fit_rejects_empty_dimensions() {
    assert_eq!(
        aspect_fit_viewport(
            SurfaceSize::new(0, 720),
            SurfaceSize::new(320, 200)
        ),
        None
    );
}

#[test]
fn image_validation_accepts_exact_rgba_length() {
    assert!(validate_image_data(2, 3, 24).is_ok());
}

#[test]
fn image_validation_rejects_empty_or_truncated_images() {
    assert!(matches!(
        validate_image_data(0, 3, 0),
        Err(RenderError::EmptyImage)
    ));
    assert!(matches!(
        validate_image_data(2, 3, 23),
        Err(RenderError::InvalidImageData { expected: 24, actual: 23, .. })
    ));
}

mod gpu;

#[test]
fn only_immediate_or_mailbox_presentation_is_unpaced() {
    use wgpu::PresentMode::{Fifo, FifoRelaxed, Immediate, Mailbox};
    assert!(!presents_unpaced(&[Fifo]), "wgpu GL outside Windows");
    assert!(!presents_unpaced(&[Fifo, FifoRelaxed]));
    assert!(presents_unpaced(&[Fifo, Immediate]));
    assert!(presents_unpaced(&[Fifo, Mailbox]));
}

#[test]
fn a_reduced_scene_view_crops_the_full_view_at_the_same_scale() {
    let full = scene_view_tangents(900, 11, 1600, 900);
    let status_bar = scene_view_tangents(900, 10, 1600, 756);
    let smaller = scene_view_tangents(900, 5, 800, 378);
    assert!((status_bar[0] - full[0]).abs() < 1e-5);
    assert!((status_bar[1] - full[1] * 756.0 / 900.0).abs() < 1e-5);
    assert!((smaller[0] - full[0]).abs() < 1e-5);
    assert!((smaller[1] - status_bar[1]).abs() < 1e-5);
}
