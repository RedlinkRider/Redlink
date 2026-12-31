//! The scene's view: its light, its size on the surface and its field of
//! view.

use glam::{Mat4, camera::rh};

use crate::{Renderer, SurfaceSize};

/// A rectangle of the surface in device pixels.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct PixelRect {
    pub(super) x: u32,
    pub(super) y: u32,
    pub(super) width: u32,
    pub(super) height: u32,
}

impl PixelRect {
    /// All of a surface of this size.
    pub(super) const fn whole(width: u32, height: u32) -> Self {
        Self { x: 0, y: 0, width, height }
    }

    /// Scales what `pass` draws next into this rectangle.
    pub(super) fn set_viewport(self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_viewport(
            self.x as f32,
            self.y as f32,
            self.width as f32,
            self.height as f32,
            0.0,
            1.0,
        );
    }
}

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

/// Rows of Doom's status bar, of the screen's 200. Source: `SBARHEIGHT`.
const STATUS_BAR_HEIGHT: u8 = 32;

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
    /// [`Self::set_camera`]. See the [example](Self::set_screen_blocks).
    pub const fn set_view_light(&mut self, light: ViewLight) {
        self.light = light;
    }

    /// Sets Redlink's view-size step, at least 2. From 11 on the view fills the
    /// surface, or what [a status bar](Self::set_status_bar_height) leaves of
    /// it, and the steps only tell the application which HUD to show.
    ///
    /// The view settings together:
    ///
    /// ```no_run
    /// use redlink_render::{CameraPose, ColorBlindFilter, RenderError, Renderer, ViewLight, ViewPalette};
    ///
    /// fn apply(renderer: &mut Renderer<'_>, palette: &ViewPalette) -> Result<(), RenderError> {
    ///     renderer.set_screen_blocks(11);
    ///     assert_eq!(renderer.screen_blocks(), 11);
    ///     // A status bar of a WAD can take more room, and at any step.
    ///     renderer.set_status_bar_height(Some(40));
    ///     renderer.set_field_of_view_degrees(100.0);
    ///     let [horizontal, _] = renderer.scene_view_tangents();
    ///     println!("{} degrees wide", 2.0 * horizontal.atan().to_degrees());
    ///
    ///     renderer.set_hall_of_mirrors(true);
    ///     renderer.set_transparent_background(false);
    ///
    ///     // These take effect with the next camera.
    ///     renderer.set_view_light(ViewLight { extra_light: 1, ..Default::default() });
    ///     renderer.set_stretch_sky(false);
    ///     renderer.set_dynamic_sky(true);
    ///     let camera = CameraPose::from_map(0.0, 0.0, 41.0, 0.0, 0.0)?;
    ///     renderer.set_camera(camera.position, camera.forward, 0)?;
    ///
    ///     // And these with the next palette.
    ///     renderer.set_gamma(2);
    ///     println!("gamma correction {}", renderer.gamma());
    ///     if renderer.set_color_blind_filter(ColorBlindFilter::Deuteranopia) {
    ///         println!("the filter changed");
    ///     }
    ///     renderer.set_palette(&palette.plain, &palette.lit)
    /// }
    /// ```
    pub fn set_screen_blocks(&mut self, blocks: u8) {
        let blocks = blocks.max(2);
        if blocks != self.screen_blocks {
            self.screen_blocks = blocks;
            self.hall_of_mirrors.forget();
        }
    }

    /// Sets how many of the screen's 200 rows the status bar takes. The view
    /// and the map end where it begins. With `None` they are Doom's 32 up to
    /// step 10, and none above.
    /// See the [example](Self::set_screen_blocks).
    pub fn set_status_bar_height(&mut self, rows: Option<u8>) {
        let rows = rows.map(|rows| rows.min(200));
        if rows != self.status_bar_height {
            self.status_bar_height = rows;
            self.hall_of_mirrors.forget();
        }
    }

    /// Sets the horizontal field of view of a 4:3 view in degrees, clamped to
    /// [`FIELD_OF_VIEW_RANGE_DEGREES`].
    /// See the [example](Self::set_screen_blocks).
    pub fn set_field_of_view_degrees(&mut self, degrees: f32) {
        let (narrowest, widest) = FIELD_OF_VIEW_RANGE_DEGREES;
        if degrees.is_finite() {
            self.field_of_view_degrees = degrees.clamp(narrowest, widest);
        }
    }

    /// Current view-size step. See the [example](Self::set_screen_blocks).
    #[must_use]
    pub const fn screen_blocks(&self) -> u8 {
        self.screen_blocks
    }

    /// Tangents of the scene's horizontal and vertical half view angles.
    /// See the [example](Self::set_screen_blocks).
    #[must_use]
    pub fn scene_view_tangents(&self) -> [f32; 2] {
        let PixelRect { width, height, .. } = self.scene_viewport();
        scene_view_tangents(
            self.surface_size(),
            self.screen_blocks,
            self.field_of_view_degrees,
            width,
            height,
        )
    }

    /// Where the surface shows the scene.
    pub(super) fn scene_viewport(&self) -> PixelRect {
        let blocks = u32::from(self.screen_blocks.min(10));
        let area = self.map_area();
        let width = (area.width * blocks / 10).max(1);
        let height = (area.height * blocks / 10).max(1);
        PixelRect {
            x: (area.width - width) / 2,
            y: (area.height - height) / 2,
            width,
            height,
        }
    }

    /// The rows of the status bar.
    fn status_bar_rows(&self) -> u32 {
        let usual =
            if self.screen_blocks <= 10 { STATUS_BAR_HEIGHT } else { 0 };
        self.status_bar_height.unwrap_or(usual).into()
    }

    /// The screen above the status bar, which the map fills.
    pub(super) fn map_area(&self) -> PixelRect {
        let surface = self.surface_size();
        let height = surface.height * (200 - self.status_bar_rows()) / 200;
        PixelRect::whole(surface.width, height.max(1))
    }

    /// The scene or map that the border fill surrounds, when it shows.
    pub(super) fn bordered_area(&self) -> Option<PixelRect> {
        self.scene.as_ref()?;
        let surface = self.surface_size();
        let wide =
            surface.width as f32 * 240.0 / surface.height.max(1) as f32 > 320.0;
        // The border flanks the status bar on wide screens. One of a WAD can
        // have gaps, which show it, too.
        let own = self.status_bar_height.is_some();
        let below = self.status_bar_rows() > 0 && (wide || own);
        if self.map_view.is_some() {
            // The map covers the whole width above the status bar.
            below.then(|| self.map_area())
        } else {
            (self.screen_blocks < 10 || below).then(|| self.scene_viewport())
        }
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
    let full_height = surface_height * f32::from(screen_blocks.min(10)) / 10.0;
    let aspect = (surface_width / surface_height).min(4.0 / 3.0);
    let horizontal_4_3 = (field_of_view_degrees.to_radians() * 0.5).tan();
    let vertical =
        horizontal_4_3 / aspect * height.max(1) as f32 / full_height.max(1.0);
    [
        vertical * width.max(1) as f32 / height.max(1) as f32,
        vertical / PIXEL_STRETCH,
    ]
}
