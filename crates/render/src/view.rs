//! The scene's view: its light, its size on the surface and its field of
//! view.

use glam::{Mat4, camera::rh};

use crate::{Renderer, SurfaceSize};

/// Light the whole view is drawn in besides each sector's light.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewLight {
    /// Light steps added to every sector light. Source: `extralight`.
    pub extra_light: i32,
    /// A colormap row every surface and world sprite takes whatever its
    /// light, as invulnerability and light amplification give. Source:
    /// `fixedcolormap`.
    pub fixed_colormap: Option<u32>,
    /// Whether the sky takes the fixed colormap too; the original draws it
    /// unchanged.
    pub fixed_sky: bool,
}

/// Horizontal field of view of a full-surface 4:3 view. Wider surfaces show
/// more to the sides and narrower ones less above and below.
pub const DEFAULT_FIELD_OF_VIEW_DEGREES: f32 = 90.0;
/// Narrowest and widest selectable field of view, in degrees at 4:3.
pub const FIELD_OF_VIEW_RANGE_DEGREES: (f32, f32) = (60.0, 120.0);

/// Display height of a world unit against its width, from the original's
/// 320x200 view shown at 4:3.
const PIXEL_STRETCH: f32 = 1.2;

/// Projection whose half view angles have the given horizontal and vertical
/// tangents.
pub(super) fn perspective(tangents: [f32; 2]) -> Mat4 {
    rh::proj::directx::perspective(
        2.0 * tangents[1].atan(),
        tangents[0] / tangents[1],
        1.0,
        32_768.0,
    )
}

impl Renderer<'_> {
    /// Sets the view's extra light and fixed colormap from the next
    /// [`Self::set_camera`].
    pub const fn set_view_light(&mut self, light: ViewLight) {
        self.light = light;
    }

    /// Sets Redlink's view-size step, clamped to 2..=12. Steps 11 and 12 fill
    /// the surface, with different HUD visibility.
    pub fn set_screen_blocks(&mut self, blocks: u8) {
        let blocks = blocks.clamp(2, 12);
        if blocks != self.screen_blocks {
            self.screen_blocks = blocks;
            self.hall_of_mirrors.forget();
        }
    }

    /// Sets the horizontal field of view of a 4:3 view in degrees, clamped to
    /// [`FIELD_OF_VIEW_RANGE_DEGREES`].
    pub fn set_field_of_view_degrees(&mut self, degrees: f32) {
        let (narrowest, widest) = FIELD_OF_VIEW_RANGE_DEGREES;
        if degrees.is_finite() {
            self.field_of_view_degrees = degrees.clamp(narrowest, widest);
        }
    }

    /// Current view-size step.
    #[must_use]
    pub const fn screen_blocks(&self) -> u8 {
        self.screen_blocks
    }

    /// Tangents of the scene's horizontal and vertical half view angles.
    #[must_use]
    pub fn scene_view_tangents(&self) -> [f32; 2] {
        let (_, _, width, height) = self.scene_viewport();
        scene_view_tangents(
            SurfaceSize::new(
                self.configuration.width,
                self.configuration.height,
            ),
            self.screen_blocks,
            self.field_of_view_degrees,
            width,
            height,
        )
    }

    pub(super) fn scene_viewport(&self) -> (u32, u32, u32, u32) {
        if self.screen_blocks >= 11 {
            return (0, 0, self.configuration.width, self.configuration.height);
        }
        let viewport_width =
            (self.configuration.width * u32::from(self.screen_blocks) / 10)
                .max(1);
        let scene_area_height = self.map_area().3;
        let viewport_height =
            (scene_area_height * u32::from(self.screen_blocks) / 10).max(1);
        let viewport_x = (self.configuration.width - viewport_width) / 2;
        let viewport_y = (scene_area_height - viewport_height) / 2;
        (viewport_x, viewport_y, viewport_width, viewport_height)
    }

    /// The screen above the status bar, which the map fills.
    pub(super) fn map_area(&self) -> (u32, u32, u32, u32) {
        let height = (self.configuration.height * 168 / 200).max(1);
        (0, 0, self.configuration.width, height)
    }
}

/// Tangents of the half view angles in world units. A reduced view keeps the
/// full-surface view's scale and shows its middle, so the status bar and
/// border crop the scene instead of shrinking it.
pub(super) fn scene_view_tangents(
    surface: SurfaceSize,
    screen_blocks: u8,
    field_of_view_degrees: f32,
    width: u32,
    height: u32,
) -> [f32; 2] {
    let surface_width = surface.width.max(1) as f32;
    let surface_height = surface.height.max(1) as f32;
    let full_height = if screen_blocks >= 11 {
        surface_height
    } else {
        surface_height * f32::from(screen_blocks) / 10.0
    };
    let aspect = (surface_width / surface_height).min(4.0 / 3.0);
    let horizontal_4_3 = (field_of_view_degrees.to_radians() * 0.5).tan();
    let vertical =
        horizontal_4_3 / aspect * height.max(1) as f32 / full_height.max(1.0);
    [
        vertical * width.max(1) as f32 / height.max(1) as f32,
        vertical / PIXEL_STRETCH,
    ]
}
