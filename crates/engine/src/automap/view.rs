//! Map-space automap camera: zoom, pan, follow and full-map toggling.
//!
//! Scale is in frame heights per map unit, independent of resolution.
//! Classic per-tic rates are converted to per-second rates.

use crate::level::{MapPoint, RuntimeLevel};
use crate::player::PLAYER_RADIUS;

/// Classic zoom factor per tic (`M_ZOOMIN`).
const ZOOM_PER_TIC: f64 = 1.02;
/// Classic tic rate the automap rates are defined against.
const CLASSIC_TICS_PER_SECOND: f64 = 35.0;
/// Classic pan of 4 pixels per tic across a 168-pixel-high map frame, in
/// frame heights per second.
const PAN_FRAME_HEIGHTS_PER_SECOND: f64 = 4.0 / 168.0 * CLASSIC_TICS_PER_SECOND;
/// The classic initial scale is the whole-map scale divided by this.
const INITIAL_ZOOM_OUT: f64 = 0.7;
/// Classic grid spacing: one 128-unit blockmap block.
const GRID_SPACING: f64 = 128.0;

/// Continuous automap controls for one frame, each in `-1.0..=1.0`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AutomapViewInput {
    /// Pan towards +x (east). Ignored while following the player.
    pub pan_x: f64,
    /// Pan towards +y (north). Ignored while following the player.
    pub pan_y: f64,
    /// Positive zooms in.
    pub zoom: f64,
}

/// The automap's view of the map.
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_engine::{AutomapView, AutomapViewInput, MapPoint};
///
/// let player = MapPoint { x: 0.0, y: 0.0 };
/// let level = room::level()?;
/// let mut view = AutomapView::new(&level, player, 16.0 / 9.0).ok_or("no lines")?;
/// assert_eq!((view.center(), view.to_frame(player)), (player, [0.0, 0.0]));
///
/// // Half a second of zooming in, with the player in the middle.
/// let scale = view.scale();
/// let input = AutomapViewInput { zoom: 1.0, ..Default::default() };
/// view.update(input, player, 0.5);
/// assert!(view.scale() > scale && view.follows_player());
///
/// // Look around freely, then at the whole map and back.
/// view.toggle_follow();
/// view.update(AutomapViewInput { pan_x: 1.0, ..Default::default() }, player, 0.5);
/// assert!(view.center().x > 0.0);
/// let zoomed = view.scale();
/// view.toggle_whole_map();
/// assert!(view.scale() < zoomed);
/// view.toggle_whole_map();
/// assert_eq!(view.scale(), zoomed);
///
/// view.toggle_grid();
/// let (_, spacing) = view.grid().ok_or("no grid")?;
/// assert_eq!(spacing, 128.0);
///
/// // The window became narrower, and the map was closed and opened.
/// view.set_aspect(4.0 / 3.0);
/// view.reopen(player);
/// assert_eq!(view.center(), player);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutomapView {
    min: MapPoint,
    max: MapPoint,
    center: MapPoint,
    /// Frame heights per map unit.
    scale: f64,
    /// Frame width divided by frame height.
    aspect: f64,
    follow: bool,
    grid: bool,
    /// Where the grid's lines cross: the blockmap origin.
    grid_origin: MapPoint,
    /// Scale and centre saved while the whole map is shown.
    saved: Option<(MapPoint, f64)>,
}

impl AutomapView {
    /// A view of `level` centred on `focus` at the classic initial zoom.
    /// Returns `None` for a level without lines or a non-positive aspect.
    /// See the [example](Self).
    #[must_use]
    pub fn new(
        level: &RuntimeLevel,
        focus: MapPoint,
        aspect: f64,
    ) -> Option<Self> {
        if !(aspect.is_finite() && aspect > 0.0) {
            return None;
        }
        let mut points = level.lines().flat_map(|line| [line.start, line.end]);
        let first = points.next()?;
        let (min, max) = points.fold((first, first), |(min, max), point| {
            (
                MapPoint { x: min.x.min(point.x), y: min.y.min(point.y) },
                MapPoint { x: max.x.max(point.x), y: max.y.max(point.y) },
            )
        });
        let mut view = Self {
            min,
            max,
            center: focus,
            scale: 0.0,
            aspect,
            follow: true,
            grid: false,
            grid_origin: level.blockmap_origin(),
            saved: None,
        };
        view.scale = view.clamp_scale(view.min_scale() / INITIAL_ZOOM_OUT);
        view.center = view.clamp_center(focus);
        Some(view)
    }

    #[must_use]
    /// Current map-space point at the centre of the view.
    /// See the [example](Self).
    pub const fn center(&self) -> MapPoint {
        self.center
    }

    /// Frame heights per map unit. See the [example](Self).
    #[must_use]
    pub const fn scale(&self) -> f64 {
        self.scale
    }

    #[must_use]
    /// Whether the view currently tracks the player. See the [example](Self).
    pub const fn follows_player(&self) -> bool {
        self.follow
    }

    /// Updates the frame aspect after a resize, keeping the scale in range.
    /// See the [example](Self).
    pub fn set_aspect(&mut self, aspect: f64) {
        if aspect.is_finite() && aspect > 0.0 {
            self.aspect = aspect;
            self.scale = self.clamp_scale(self.scale);
        }
    }

    /// Enables or disables the square map grid. See the [example](Self).
    pub fn toggle_grid(&mut self) {
        self.grid = !self.grid;
    }

    /// The grid's origin and spacing when the grid is shown, aligned to the
    /// blockmap's blocks. Source: `AM_drawGrid`. See the [example](Self).
    #[must_use]
    pub fn grid(&self) -> Option<(MapPoint, f64)> {
        self.grid.then_some((self.grid_origin, GRID_SPACING))
    }

    /// Opens the map again centred on `focus`, keeping the scale and forgetting
    /// the whole-map toggle, as `AM_initVariables` does.
    /// See the [example](Self).
    pub fn reopen(&mut self, focus: MapPoint) {
        self.saved = None;
        self.center = self.clamp_center(focus);
    }

    /// Toggles whether the view follows the player. See the [example](Self).
    pub fn toggle_follow(&mut self) {
        self.follow = !self.follow;
    }

    /// Switches between the whole map and the previous scale and centre, like
    /// the classic `0` key. See the [example](Self).
    pub fn toggle_whole_map(&mut self) {
        if let Some((center, scale)) = self.saved.take() {
            self.center = self.clamp_center(center);
            self.scale = self.clamp_scale(scale);
        } else {
            self.saved = Some((self.center, self.scale));
            self.scale = self.min_scale();
            self.center = MapPoint {
                x: f64::midpoint(self.min.x, self.max.x),
                y: f64::midpoint(self.min.y, self.max.y),
            };
        }
    }

    /// Applies zoom and pan for `elapsed_seconds`, then follows `player` when
    /// follow mode is on. See the [example](Self).
    pub fn update(
        &mut self,
        input: AutomapViewInput,
        player: MapPoint,
        elapsed_seconds: f64,
    ) {
        if !(elapsed_seconds.is_finite() && elapsed_seconds > 0.0) {
            return;
        }
        let tics = elapsed_seconds * CLASSIC_TICS_PER_SECOND;
        let zoom = input.zoom.clamp(-1.0, 1.0);
        if zoom != 0.0 {
            self.scale =
                self.clamp_scale(self.scale * ZOOM_PER_TIC.powf(zoom * tics));
        }
        let target = if self.follow {
            player
        } else {
            let pan =
                PAN_FRAME_HEIGHTS_PER_SECOND * elapsed_seconds / self.scale;
            MapPoint {
                x: self.center.x + input.pan_x.clamp(-1.0, 1.0) * pan,
                y: self.center.y + input.pan_y.clamp(-1.0, 1.0) * pan,
            }
        };
        self.center = self.clamp_center(target);
    }

    /// Maps a map point to normalized device coordinates, where the frame spans
    /// `-1.0..=1.0` on both axes and +y is up. See the [example](Self).
    #[must_use]
    pub fn to_frame(&self, point: MapPoint) -> [f64; 2] {
        [
            (point.x - self.center.x) * self.scale * 2.0 / self.aspect,
            (point.y - self.center.y) * self.scale * 2.0,
        ]
    }

    /// The scale that fits the whole map in the frame.
    fn min_scale(&self) -> f64 {
        let width = (self.max.x - self.min.x).max(1.0);
        let height = (self.max.y - self.min.y).max(1.0);
        (1.0 / height).min(self.aspect / width)
    }

    /// The classic closest zoom: two player radii fill the frame height.
    fn max_scale(&self) -> f64 {
        (1.0 / (2.0 * PLAYER_RADIUS)).max(self.min_scale())
    }

    fn clamp_scale(&self, scale: f64) -> f64 {
        scale.clamp(self.min_scale(), self.max_scale())
    }

    /// Keeps the view centre within the map bounds, as the classic view
    /// keeps its window over the map.
    fn clamp_center(&self, point: MapPoint) -> MapPoint {
        MapPoint {
            x: point.x.clamp(self.min.x, self.max.x),
            y: point.y.clamp(self.min.y, self.max.y),
        }
    }
}
