use super::*;
use crate::image::{aspect_fit_viewport, gamma_corrected, validate_image_data};
use crate::surface::presents_unpaced;
use crate::view::{PixelRect, scene_view_tangents};

#[test]
fn camera_pose_preserves_eye_height_and_maps_north_to_negative_z() {
    let pose = CameraPose::from_map(12.0, -34.0, 65.0, 0.0, 0.0)
        .expect("renderable pose");
    assert_eq!(pose.position, [12.0, 65.0, 34.0]);
    assert_eq!(pose.forward, [1.0, 0.0, 0.0]);
    let pose = CameraPose::from_map(
        0.0,
        0.0,
        41.0,
        90_f64.to_radians(),
        30_f64.to_radians(),
    )
    .expect("pitched view");
    assert!(pose.forward[0].abs() < f32::EPSILON);
    assert!((pose.forward[1] - 0.5).abs() < f32::EPSILON);
    assert!((pose.forward[2] + 30_f32.to_radians().cos()).abs() < f32::EPSILON);
}

#[test]
fn camera_pose_rejects_unrepresentable_coordinates_and_angles() {
    for x in [f64::INFINITY, f64::from(f32::MAX) * 2.0] {
        assert!(CameraPose::from_map(x, 0.0, 41.0, 0.0, 0.0).is_err());
    }
    assert!(CameraPose::from_map(0.0, 0.0, 41.0, f64::NAN, 0.0).is_err());
    assert!(CameraPose::from_map(0.0, 0.0, 41.0, 0.0, f64::INFINITY).is_err());
}

#[test]
fn renderer_backend_preserves_wgpu_backend_identity() {
    for backend in wgpu::Backend::ALL {
        assert_eq!(
            backend::RendererBackend::from_wgpu(backend).wgpu_backend,
            backend
        );
    }
}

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
        Some(PixelRect { x: 64, y: 0, width: 1152, height: 720 })
    );
}

#[test]
fn aspect_fit_letterboxes_a_tall_surface() {
    assert_eq!(
        aspect_fit_viewport(
            SurfaceSize::new(800, 800),
            SurfaceSize::new(320, 200)
        ),
        Some(PixelRect { x: 0, y: 150, width: 800, height: 500 })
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

#[test]
fn gamma_brightens_colours_but_not_alpha_and_off_changes_nothing() {
    let colours = [0, 128, 255, 128];
    assert_eq!(gamma_corrected(&colours, 0).as_ref(), &colours);
    assert_eq!(gamma_corrected(&colours, 4).as_ref(), &[0, 181, 255, 128]);
    let levels: Vec<u8> = (0..GAMMA_LEVELS)
        .map(|level| gamma_corrected(&colours, level)[1])
        .collect();
    assert!(levels.windows(2).all(|pair| pair[0] < pair[1]), "{levels:?}");
}

mod blending;
mod door_pegging;
mod gpu;
mod hall_of_mirrors;
mod sector_colormaps;
mod texture_scroll;
mod transferred_sky;
mod true_color;

#[test]
fn only_immediate_or_mailbox_presentation_is_unpaced() {
    use wgpu::PresentMode::{Fifo, FifoRelaxed, Immediate, Mailbox};
    assert!(!presents_unpaced(&[Fifo]), "wgpu GL outside Windows");
    assert!(!presents_unpaced(&[Fifo, FifoRelaxed]));
    assert!(presents_unpaced(&[Fifo, Immediate]));
    assert!(presents_unpaced(&[Fifo, Mailbox]));
}

#[test]
fn scene_view_matches_the_classic_4_3_camera() {
    let [horizontal, vertical] = scene_view_tangents(
        SurfaceSize::new(640, 480),
        11,
        DEFAULT_FIELD_OF_VIEW_DEGREES,
        640,
        480,
    );
    assert!((horizontal - 1.0).abs() < 1e-5);
    assert!((vertical - 0.625).abs() < 1e-5);
}

#[test]
fn scene_view_widens_on_wide_surfaces_and_heightens_on_narrow_ones() {
    let wide = scene_view_tangents(
        SurfaceSize::new(1600, 900),
        11,
        DEFAULT_FIELD_OF_VIEW_DEGREES,
        1600,
        900,
    );
    assert!((wide[0] - 0.75 * 16.0 / 9.0).abs() < 1e-5);
    assert!((wide[1] - 0.625).abs() < 1e-5);
    let narrow = scene_view_tangents(
        SurfaceSize::new(900, 900),
        11,
        DEFAULT_FIELD_OF_VIEW_DEGREES,
        900,
        900,
    );
    assert!((narrow[0] - 1.0).abs() < 1e-5);
    assert!((narrow[1] - 1.0 / 1.2).abs() < 1e-5);
}

#[test]
fn a_reduced_scene_view_crops_the_full_view_at_the_same_scale() {
    let surface = SurfaceSize::new(1600, 900);
    let full = scene_view_tangents(
        surface,
        11,
        DEFAULT_FIELD_OF_VIEW_DEGREES,
        1600,
        900,
    );
    let status_bar = scene_view_tangents(
        surface,
        10,
        DEFAULT_FIELD_OF_VIEW_DEGREES,
        1600,
        756,
    );
    let smaller = scene_view_tangents(
        surface,
        5,
        DEFAULT_FIELD_OF_VIEW_DEGREES,
        800,
        378,
    );
    assert!((status_bar[0] - full[0]).abs() < 1e-5);
    assert!((status_bar[1] - full[1] * 756.0 / 900.0).abs() < 1e-5);
    assert!((smaller[0] - full[0]).abs() < 1e-5);
    assert!((smaller[1] - status_bar[1]).abs() < 1e-5);
}

#[test]
fn a_narrower_field_of_view_shrinks_the_tangents() {
    let [horizontal, vertical] =
        scene_view_tangents(SurfaceSize::new(640, 480), 11, 60.0, 640, 480);
    assert!((horizontal - 30.0_f32.to_radians().tan()).abs() < 1e-5);
    assert!((vertical - horizontal * 0.75 / 1.2).abs() < 1e-5);
}
