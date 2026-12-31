//! Application adapter for the engine automap: key handling, palette
//! colours and renderer uploads.

use redlink_engine::{
    AUTOMAP_MARK_SLOTS, AutomapCheat, AutomapLine, AutomapLineStyle,
    AutomapMarks, AutomapState, AutomapView, AutomapViewInput, MapPoint,
    PlayerBody, RuntimeLevel, crosshair, player_arrow, thing_triangles,
};
use redlink_render::mesh::SurfaceOwner;
use redlink_render::{
    MapGrid, MapLine, MapLineSet, MapView, RenderError, Renderer, ScreenSprite,
    SmallMap, screen_ndc_position,
};

use crate::screen::ScreenPicture;
use redlink_definitions::GameMessage;
use redlink_ui::StatusBarMinimap;
use winit::keyboard::KeyCode;

/// One classic pixel of the 200-line screen, in frame heights.
const LINE_WIDTH: f32 = 1.0 / 200.0;
/// The lines of a small map, in heights of the screen.
const SMALL_LINE_WIDTH: f32 = 1.0 / 400.0;

/// Classic automap palette indices (linuxdoom-1.10 `am_map.c`).
const fn palette_index(style: AutomapLineStyle) -> u8 {
    match style {
        AutomapLineStyle::Wall | AutomapLineStyle::Secret => 176,
        AutomapLineStyle::Teleporter => 184,
        AutomapLineStyle::FloorStep => 64,
        AutomapLineStyle::CeilingStep => 231,
        AutomapLineStyle::Unchanged => 96,
        AutomapLineStyle::Unmapped => 99,
        AutomapLineStyle::Player => 209,
        AutomapLineStyle::Thing => 112,
        AutomapLineStyle::Crosshair => 96,
    }
}

/// Classic pictures of the mark digits, by mark slot.
pub(crate) const MARK_DIGITS: [&str; AUTOMAP_MARK_SLOTS] = [
    "AMMNUM0", "AMMNUM1", "AMMNUM2", "AMMNUM3", "AMMNUM4", "AMMNUM5",
    "AMMNUM6", "AMMNUM7", "AMMNUM8", "AMMNUM9",
];

/// Seconds between visible-surface samples: one classic tic, since the
/// classic world and its automap marking change at most once per tic.
const SAMPLE_SECONDS: f64 = 1.0 / 35.0;

/// Paces visible-surface samples to at most one per [`SAMPLE_SECONDS`].
#[derive(Debug)]
struct SamplePacer {
    since_sample: f64,
}

impl SamplePacer {
    /// Due at once, so a level's first view is mapped immediately.
    const fn new() -> Self {
        Self { since_sample: SAMPLE_SECONDS }
    }

    /// Advances by `elapsed` seconds; returns whether a sample is due.
    /// Keeps the phase, so the rate holds at any frame rate, but a long
    /// frame yields one sample, not a burst.
    fn due(&mut self, elapsed: f64) -> bool {
        self.since_sample += elapsed;
        let due = self.since_sample >= SAMPLE_SECONDS;
        if due {
            self.since_sample %= SAMPLE_SECONDS;
        }
        due
    }
}

const BACKGROUND_INDEX: u8 = 0;
const GRID_INDEX: u8 = 104;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct PanKeys {
    left: bool,
    right: bool,
    up: bool,
    down: bool,
    zoom_in: bool,
    zoom_out: bool,
}

impl PanKeys {
    fn input(self) -> AutomapViewInput {
        let axis = |positive: bool, negative: bool| {
            f64::from(u8::from(positive)) - f64::from(u8::from(negative))
        };
        AutomapViewInput {
            pan_x: axis(self.right, self.left),
            pan_y: axis(self.up, self.down),
            zoom: axis(self.zoom_in, self.zoom_out),
        }
    }
}

pub(crate) struct AutomapController {
    state: AutomapState,
    view: AutomapView,
    aspect: f64,
    keys: PanKeys,
    open: bool,
    /// Whether the renderer currently shows the map.
    shown: bool,
    /// Whether the renderer currently has a small map to show.
    small_shown: bool,
    /// Whether level lines must be reclassified and uploaded.
    dirty: bool,
    level_lines: Vec<MapLine>,
    /// The player arrow and, with the things display, every thing.
    markers: Vec<MapLine>,
    /// Reused buffer for visible-surface bitsets from the renderer.
    visible_surfaces: Vec<u32>,
    sampling: SamplePacer,
    marks: AutomapMarks,
    /// Digit picture of every mark slot, when the IWAD provides it.
    digits: [Option<ScreenPicture>; AUTOMAP_MARK_SLOTS],
    /// The message the last automap key gave.
    message: Option<GameMessage>,
    /// Whether the map was just opened and must centre on the player.
    recenter: bool,
}

impl AutomapController {
    pub(crate) fn new(
        level: &RuntimeLevel,
        body: &PlayerBody,
        aspect: f64,
        digits: [Option<ScreenPicture>; AUTOMAP_MARK_SLOTS],
    ) -> Option<Self> {
        let view = AutomapView::new(level, body.position(), aspect)?;
        let state = AutomapState::new(level);
        Some(Self {
            state,
            view,
            aspect,
            keys: PanKeys::default(),
            open: false,
            shown: false,
            small_shown: false,
            dirty: true,
            level_lines: Vec::new(),
            markers: Vec::new(),
            visible_surfaces: Vec::new(),
            sampling: SamplePacer::new(),
            marks: AutomapMarks::default(),
            digits,
            message: None,
            recenter: false,
        })
    }

    pub(super) fn clear_held_keys(&mut self) {
        self.keys = PanKeys::default();
    }

    pub(super) fn close_on_death(&mut self) {
        self.open = false;
        self.keys = PanKeys::default();
    }

    /// The lines shown so far, for a saved game.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn mapped_lines(&self) -> Vec<usize> {
        self.state.mapped_lines().collect()
    }

    /// Maps the lines a saved game had shown.
    pub(crate) fn restore_mapped(&mut self, lines: &[usize]) {
        self.state.mark_visible_lines(lines.iter().copied());
        self.dirty = true;
    }

    /// Restores per-level map knowledge and view when restarting a level.
    pub(super) fn reset_for_new_game(
        &mut self,
        level: &RuntimeLevel,
        body: &PlayerBody,
    ) {
        self.state = AutomapState::new(level);
        if let Some(view) =
            AutomapView::new(level, body.position(), self.aspect)
        {
            self.view = view;
        }
        self.keys = PanKeys::default();
        self.open = false;
        self.dirty = true;
        self.marks.clear();
        self.sampling = SamplePacer::new();
    }

    /// Handles a key change. Returns `true` when the automap consumed it.
    pub(crate) fn set_key(&mut self, code: KeyCode, pressed: bool) -> bool {
        if code == KeyCode::Tab {
            if pressed {
                self.open = !self.open;
                self.keys = PanKeys::default();
                self.recenter = self.open;
            }
            return true;
        }
        if !self.open {
            return false;
        }
        let panning = !self.view.follows_player();
        match code {
            KeyCode::KeyF if pressed => {
                self.view.toggle_follow();
                self.message = Some(if self.view.follows_player() {
                    GameMessage::FollowOn
                } else {
                    GameMessage::FollowOff
                });
            }
            KeyCode::KeyG if pressed => {
                self.view.toggle_grid();
                self.message = Some(if self.view.grid().is_some() {
                    GameMessage::GridOn
                } else {
                    GameMessage::GridOff
                });
            }
            KeyCode::KeyM if pressed => {
                let slot = self.marks.add(self.view.center());
                self.message =
                    u8::try_from(slot).ok().map(GameMessage::MarkedSpot);
            }
            KeyCode::KeyC if pressed => {
                self.marks.clear();
                self.message = Some(GameMessage::MarksCleared);
            }
            KeyCode::Digit0 | KeyCode::Numpad0 if pressed => {
                self.view.toggle_whole_map();
            }
            KeyCode::Equal | KeyCode::NumpadAdd => self.keys.zoom_in = pressed,
            KeyCode::Minus | KeyCode::NumpadSubtract => {
                self.keys.zoom_out = pressed;
            }
            KeyCode::ArrowLeft if panning => self.keys.left = pressed,
            KeyCode::ArrowRight if panning => self.keys.right = pressed,
            KeyCode::ArrowUp if panning => self.keys.up = pressed,
            KeyCode::ArrowDown if panning => self.keys.down = pressed,
            KeyCode::KeyF
            | KeyCode::KeyG
            | KeyCode::KeyM
            | KeyCode::KeyC
            | KeyCode::Digit0
            | KeyCode::Numpad0 => {}
            _ => return false,
        }
        true
    }

    pub(crate) const fn take_message(&mut self) -> Option<GameMessage> {
        self.message.take()
    }

    pub(crate) const fn is_open(&self) -> bool {
        self.open
    }

    /// Steps the `IDDT` cheat, which works only while the map is open.
    /// Source: `AM_Responder`.
    pub(crate) fn cycle_cheat(&mut self) {
        if self.open {
            self.state.cheat = self.state.cheat.next();
            self.dirty = true;
        }
    }

    /// Requests reclassification, for example after sector heights moved.
    pub(crate) fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    /// Advances the view and updates the renderer for this frame, adding
    /// the automap's viewport-space pictures to `sprites`. `frame` is the
    /// frame size in pixels.
    pub(crate) fn update(
        &mut self,
        level: &RuntimeLevel,
        body: &PlayerBody,
        frame: (u32, u32),
        elapsed_seconds: f64,
        renderer: &mut Renderer<'_>,
        sprites: &mut Vec<ScreenSprite>,
    ) -> Result<(), RenderError> {
        // Lines are mapped from what the 3D view showed, map open or not.
        if renderer.take_visible_surfaces(&mut self.visible_surfaces)
            && mark_visible_surfaces(
                &mut self.state,
                level,
                &self.visible_surfaces,
            )
        {
            self.dirty = true;
        }
        if self.sampling.due(elapsed_seconds) {
            renderer.request_visible_surfaces();
        }
        let computer_map = body.inventory().powers().computer_map();
        if self.state.computer_map != computer_map {
            self.state.computer_map = computer_map;
            self.dirty = true;
        }
        if !self.open {
            if self.shown {
                renderer.set_map_view(None)?;
                self.shown = false;
            }
            return Ok(());
        }
        self.aspect = f64::from(frame.0.max(1)) / f64::from(frame.1.max(1));
        self.view.set_aspect(self.aspect);
        if std::mem::take(&mut self.recenter) {
            self.view.reopen(body.position());
        }
        self.view.update(self.keys.input(), body.position(), elapsed_seconds);
        self.send_level_lines(level, self.shown, renderer)?;
        self.add_markers(level, body);
        let center = self.view.center();
        self.markers.push(map_line(crosshair(center)));
        renderer.set_map_lines(MapLineSet::Markers, &self.markers)?;
        renderer.set_map_view(Some(MapView {
            center: [center.x as f32, center.y as f32],
            scale: self.view.scale() as f32,
            line_width: LINE_WIDTH,
            background_index: BACKGROUND_INDEX,
            grid: self.view.grid().map(|(origin, spacing)| MapGrid {
                origin: [origin.x as f32, origin.y as f32],
                spacing: spacing as f32,
                palette_index: GRID_INDEX,
            }),
        }))?;
        self.shown = true;
        self.add_mark_sprites(frame, sprites);
        Ok(())
    }

    /// Sends the renderer what the small map of a status bar shows, which is
    /// what the automap would, around the player.
    pub(crate) fn update_small(
        &mut self,
        level: &RuntimeLevel,
        body: &PlayerBody,
        minimap: Option<StatusBarMinimap>,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), RenderError> {
        let Some(minimap) = minimap.filter(|_| !self.open) else {
            if std::mem::take(&mut self.small_shown) {
                renderer.set_small_map(None)?;
            }
            return Ok(());
        };
        self.send_level_lines(level, self.small_shown, renderer)?;
        self.add_markers(level, body);
        renderer.set_map_lines(MapLineSet::Markers, &self.markers)?;
        let center = body.position();
        renderer.set_small_map(Some(SmallMap {
            center: [center.x as f32, center.y as f32],
            units_across: minimap.units_across,
            line_width: SMALL_LINE_WIDTH,
            darkness: minimap.darkness,
        }))?;
        self.small_shown = true;
        Ok(())
    }

    /// Sends the lines of the level if they changed, or if the renderer did
    /// not show them before.
    fn send_level_lines(
        &mut self,
        level: &RuntimeLevel,
        shown: bool,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), RenderError> {
        if self.dirty || !shown {
            self.level_lines.clear();
            self.level_lines.extend(self.state.lines(level).map(map_line));
            renderer.set_map_lines(MapLineSet::Level, &self.level_lines)?;
            self.dirty = false;
        }
        Ok(())
    }

    /// The player's arrow and, with the cheat, all things.
    fn add_markers(&mut self, level: &RuntimeLevel, body: &PlayerBody) {
        let (position, yaw) = (body.position(), body.yaw_radians());
        self.markers.clear();
        self.markers.extend(player_arrow(position, yaw).map(map_line));
        if self.state.cheat == AutomapCheat::LinesAndThings {
            let things = thing_triangles(level, position, yaw);
            self.markers.extend(things.map(map_line));
        }
    }

    /// Places each mark's digit where the mark is, offset as classic
    /// pictures are.
    fn add_mark_sprites(
        &self,
        (width, height): (u32, u32),
        sprites: &mut Vec<ScreenSprite>,
    ) {
        for (slot, point) in self.marks.iter() {
            let Some(digit) = self.digits.get(slot).copied().flatten() else {
                continue;
            };
            let [x, y] = self.view.to_frame(point);
            let [x, y] =
                screen_ndc_position([x as f32, y as f32], width, height);
            sprites.push(digit.sprite_at([x, y], 1.0));
        }
    }
}

fn map_line(line: AutomapLine) -> MapLine {
    let point = |point: MapPoint| [point.x as f32, point.y as f32];
    MapLine {
        start: point(line.start),
        end: point(line.end),
        palette_index: palette_index(line.style),
    }
}

#[cfg(test)]
mod tests;

/// Map walls directly and expand visible planes through their subsector segs.
fn mark_visible_surfaces(
    state: &mut AutomapState,
    level: &RuntimeLevel,
    words: &[u32],
) -> bool {
    let mut changed = false;
    for (index, &word) in words.iter().enumerate() {
        let Some(base) =
            u32::try_from(index).ok().and_then(|index| index.checked_mul(32))
        else {
            break;
        };
        let mut bits = word;
        while bits != 0 {
            let id = base + bits.trailing_zeros();
            bits &= bits - 1;
            changed |= match SurfaceOwner::from_id(id) {
                SurfaceOwner::Line(line) => state.mark_visible_lines([line]),
                SurfaceOwner::Subsector(subsector) => {
                    state.mark_visible_lines(level.subsector_lines(subsector))
                }
            };
        }
    }
    changed
}
