//! The developer menu: its layout, selection and hit testing.

use redlink_render::ScreenSprite;

use redlink_resources::LumpName;

use crate::{
    ScreenFont, ScreenPicture, ScreenPictures, ScreenUi, ScreenUiBuilder,
    ScreenUiId,
};

const ITEM_STEP: f32 = 14.0;
const FIRST_ITEM_Y: f32 = 88.0;
const TITLE_Y: f32 = 64.0;
const TEXT_INSET: f32 = 4.0;
const SCREEN_MARGIN: f32 = 4.0;
const STRIPE_TOP_OFFSET: f32 = 3.0;
const CURSOR_GAP: f32 = 8.0;
const STRIPE_TILE_WIDTH: f32 = 8.0;
const TITLE: &str = concat!("REDLINK V", env!("CARGO_PKG_VERSION"));

/// Items by column: session and developer switches, settings, then
/// compatibility flags.
const COLUMNS: [&[DebugMenuAction]; 3] = [
    &[
        DebugMenuAction::Resume,
        DebugMenuAction::ToggleNoclip,
        DebugMenuAction::ToggleFps,
        DebugMenuAction::Quit,
    ],
    &[
        DebugMenuAction::ToggleAlwaysRun,
        DebugMenuAction::ToggleFieldOfView,
        DebugMenuAction::ChangeHudSize,
        DebugMenuAction::ToggleScreenMelt,
    ],
    &[
        DebugMenuAction::ToggleGhostMonsters,
        DebugMenuAction::ToggleWholeLineSlides,
        DebugMenuAction::ToggleCorpseSlides,
        DebugMenuAction::TogglePlanePassing,
    ],
];
/// Space between a row of columns and the row wrapped below it.
const BAND_GAP: f32 = 10.0;
/// The height of the 320 by 200 screen the menu is laid out on.
const SCREEN_HEIGHT: f32 = 200.0;

/// Input that moves or activates a debug-menu selection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DebugMenuInput {
    Previous,
    Next,
    Left,
    Right,
    Activate,
}

/// Session-level action selected from the debug menu.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DebugMenuAction {
    Resume,
    ToggleNoclip,
    ToggleFps,
    ToggleGhostMonsters,
    ToggleAlwaysRun,
    ToggleFieldOfView,
    ChangeHudSize,
    ToggleScreenMelt,
    ToggleWholeLineSlides,
    ToggleCorpseSlides,
    TogglePlanePassing,
    Quit,
}

impl DebugMenuAction {
    const fn label(self) -> &'static str {
        match self {
            Self::Resume => "RESUME GAME",
            Self::ToggleNoclip => "NOCLIP CHEAT",
            Self::ToggleFps => "FPS COUNTER",
            Self::ToggleGhostMonsters => "VILE GHOSTS: ON",
            Self::ToggleAlwaysRun => "ALWAYS RUN: OFF",
            Self::ToggleFieldOfView => "FIELD OF VIEW: 90",
            Self::ChangeHudSize => "SCREEN SIZE: 10",
            Self::ToggleScreenMelt => "SCREEN MELT: ON",
            Self::ToggleWholeLineSlides => "SLIDE SNAGS: ON",
            Self::ToggleCorpseSlides => "CORPSE SLIDE: ON",
            Self::TogglePlanePassing => "PIERCE FLATS: OFF",
            Self::Quit => "QUIT GAME",
        }
    }

    const fn widest_label(self) -> &'static str {
        match self {
            Self::ToggleGhostMonsters => "VILE GHOSTS: OFF",
            Self::ToggleFieldOfView => "FIELD OF VIEW: 120",
            Self::ChangeHudSize => "SCREEN SIZE: 12",
            Self::ToggleScreenMelt => "SCREEN MELT: OFF",
            Self::ToggleWholeLineSlides => "SLIDE SNAGS: OFF",
            Self::ToggleCorpseSlides => "CORPSE SLIDE: OFF",
            Self::TogglePlanePassing => "PIERCE FLATS: OFF",
            other => other.label(),
        }
    }
}

struct Item {
    action: DebugMenuAction,
    label: String,
    label_id: ScreenUiId,
    column: usize,
    row: usize,
    left: f32,
    /// The label's line, from which its stripe and cursor are placed.
    y: f32,
    width: f32,
}

/// Clickable developer menu presentation using the mounted bitmap font. Its
/// coordinates span the whole viewport, so the columns centre in it.
pub struct DebugMenu {
    font: ScreenFont,
    stripe: [Option<ScreenPicture>; 3],
    labels: ScreenUi,
    title_id: ScreenUiId,
    items: Vec<Item>,
    cursor_id: ScreenUiId,
    text_drop: f32,
    column: usize,
    row: usize,
    width: f32,
}

impl DebugMenu {
    #[must_use]
    pub fn new(
        font: ScreenFont,
        pictures: &ScreenPictures,
        width: f32,
    ) -> Self {
        let picture = |name: &str| {
            LumpName::parse(name).ok().and_then(|name| pictures.get(name))
        };
        let stripe =
            [picture("M_LSLEFT"), picture("M_LSCNTR"), picture("M_LSRGHT")];
        let labels = COLUMNS
            .iter()
            .flat_map(|actions| actions.iter())
            .map(|action| (*action, action.label().to_owned()))
            .collect();
        let (ui, title_id, items, cursor_id) =
            build(&font, stripe, width, labels);
        Self {
            text_drop: text_drop(&font, stripe),
            font,
            stripe,
            labels: ui,
            title_id,
            items,
            cursor_id,
            column: 0,
            row: 0,
            width,
        }
    }

    /// Re-lays the columns out when the viewport width changes, keeping the
    /// labels and selection.
    pub fn set_viewport_width(&mut self, width: f32) {
        if (width - self.width).abs() < 0.5 {
            return;
        }
        let labels = self
            .items
            .iter()
            .map(|item| (item.action, item.label.clone()))
            .collect();
        (self.labels, self.title_id, self.items, self.cursor_id) =
            build(&self.font, self.stripe, width, labels);
        self.width = width;
    }

    pub fn input(&mut self, input: DebugMenuInput) -> Option<DebugMenuAction> {
        let rows = column_len(self.column);
        match input {
            DebugMenuInput::Previous => self.row = (self.row + rows - 1) % rows,
            DebugMenuInput::Next => self.row = (self.row + 1) % rows,
            DebugMenuInput::Left => {
                self.move_to_column(self.column + COLUMNS.len() - 1);
            }
            DebugMenuInput::Right => self.move_to_column(self.column + 1),
            DebugMenuInput::Activate => {
                return self.selected().map(|item| item.action);
            }
        }
        None
    }

    pub fn cursor_moved(&mut self, point: [f32; 2]) {
        if let Some((column, row)) =
            self.hit_item(point).map(|item| (item.column, item.row))
        {
            (self.column, self.row) = (column, row);
        }
    }

    pub fn click(&mut self, point: [f32; 2]) -> Option<DebugMenuAction> {
        let (column, row, action) = self
            .hit_item(point)
            .map(|item| (item.column, item.row, item.action))?;
        (self.column, self.row) = (column, row);
        Some(action)
    }

    pub fn append_sprites(&mut self, output: &mut Vec<ScreenSprite>) {
        self.labels.set_visible(self.title_id, true);
        for item in &self.items {
            self.labels.set_visible(item.label_id, true);
        }
        if let Some(position) = self
            .selected()
            .map(|item| [item.left - CURSOR_GAP, item.y + self.text_drop])
        {
            self.labels.set_position(self.cursor_id, position);
        }
        self.labels.append_sprites(output);
    }

    /// Shows whether arch-viles raise crushed corpses as ghost monsters.
    pub fn show_ghost_monsters(&mut self, enabled: bool) {
        let label =
            if enabled { "VILE GHOSTS: ON" } else { "VILE GHOSTS: OFF" };
        self.set_label(DebugMenuAction::ToggleGhostMonsters, label);
    }

    /// Shows whether the run key is inverted so the player runs by default.
    pub fn show_always_run(&mut self, enabled: bool) {
        let label = if enabled { "ALWAYS RUN: ON" } else { "ALWAYS RUN: OFF" };
        self.set_label(DebugMenuAction::ToggleAlwaysRun, label);
    }

    /// Shows whether changes of screen melt the old screen away.
    pub fn show_screen_melt(&mut self, enabled: bool) {
        let label =
            if enabled { "SCREEN MELT: ON" } else { "SCREEN MELT: OFF" };
        self.set_label(DebugMenuAction::ToggleScreenMelt, label);
    }

    /// Shows the horizontal field of view of a 4:3 view in degrees.
    pub fn show_field_of_view(&mut self, degrees: f32) {
        self.set_label(
            DebugMenuAction::ToggleFieldOfView,
            &format!("FIELD OF VIEW: {degrees:.0}"),
        );
    }

    /// Shows whether short slide traces meet whole lines.
    pub fn show_whole_line_slides(&mut self, enabled: bool) {
        let label =
            if enabled { "SLIDE SNAGS: ON" } else { "SLIDE SNAGS: OFF" };
        self.set_label(DebugMenuAction::ToggleWholeLineSlides, label);
    }

    /// Shows whether corpses half off a step slide on.
    pub fn show_corpse_slides(&mut self, enabled: bool) {
        let label =
            if enabled { "CORPSE SLIDE: ON" } else { "CORPSE SLIDE: OFF" };
        self.set_label(DebugMenuAction::ToggleCorpseSlides, label);
    }

    /// Shows whether shots pass through floors and ceilings.
    pub fn show_plane_passing(&mut self, enabled: bool) {
        let label =
            if enabled { "PIERCE FLATS: ON" } else { "PIERCE FLATS: OFF" };
        self.set_label(DebugMenuAction::TogglePlanePassing, label);
    }

    /// Shows the view-size step.
    pub fn show_hud_size(&mut self, blocks: u8) {
        self.set_label(
            DebugMenuAction::ChangeHudSize,
            &format!("SCREEN SIZE: {blocks}"),
        );
    }

    fn set_label(&mut self, action: DebugMenuAction, label: &str) {
        if let Some(item) =
            self.items.iter_mut().find(|item| item.action == action)
        {
            label.clone_into(&mut item.label);
            self.labels.set_text(item.label_id, label);
        }
    }

    fn move_to_column(&mut self, column: usize) {
        self.column = column % COLUMNS.len();
        self.row = self.row.min(column_len(self.column) - 1);
    }

    fn selected(&self) -> Option<&Item> {
        self.items
            .iter()
            .find(|item| item.column == self.column && item.row == self.row)
    }

    fn hit_item(&self, [x, y]: [f32; 2]) -> Option<&Item> {
        self.items.iter().find(|item| {
            let top = item.y - STRIPE_TOP_OFFSET;
            x >= item.left
                && x <= item.left + item.width
                && y >= top
                && y < top + ITEM_STEP
        })
    }

    /// Each item's stripe as `[left, top, right, bottom]`.
    #[cfg(test)]
    pub(crate) fn bar_rects(&self) -> Vec<[f32; 4]> {
        self.items
            .iter()
            .map(|item| {
                let top = item.y - STRIPE_TOP_OFFSET;
                [item.left, top, item.left + item.width, top + ITEM_STEP]
            })
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn bars(&self) -> Vec<(f32, f32)> {
        self.items.iter().map(|item| (item.left, item.width)).collect()
    }
}

/// Lays the title, stripes, labels and cursor out for `width`. Equal columns
/// are as wide as their widest label needs, and wider when the viewport has
/// room. The columns centre in the viewport, with the cursor's room on both
/// sides.
fn build(
    font: &ScreenFont,
    stripe: [Option<ScreenPicture>; 3],
    width: f32,
    labels: Vec<(DebugMenuAction, String)>,
) -> (ScreenUi, ScreenUiId, Vec<Item>, ScreenUiId) {
    let widest = COLUMNS
        .iter()
        .flat_map(|actions| actions.iter())
        .map(|action| font.measure_width(action.widest_label()))
        .fold(0.0_f32, f32::max);
    let fit_width = tile_ceil(widest + TEXT_INSET * 2.0);
    let side = SCREEN_MARGIN + CURSOR_GAP;
    // As many columns side by side as fit with the cursor's room at the
    // sides; the rest wrap below.
    let fitting = ((width - CURSOR_GAP) / (fit_width + CURSOR_GAP))
        .floor()
        .clamp(1.0, COLUMNS.len() as f32) as usize;
    let per_band = fitting.max(COLUMNS.len().div_ceil(2));
    let room = (width - 2.0 * side - (per_band - 1) as f32 * CURSOR_GAP)
        / per_band as f32;
    let column_width = fit_width.max(tile_floor(room));
    let total =
        per_band as f32 * column_width + (per_band - 1) as f32 * CURSOR_GAP;
    let band_rows: Vec<usize> = COLUMNS
        .chunks(per_band)
        .map(|columns| columns.iter().map(|actions| actions.len()).max())
        .map(Option::unwrap_or_default)
        .collect();
    let height = band_rows.iter().sum::<usize>() as f32 * ITEM_STEP
        + (band_rows.len().saturating_sub(1)) as f32 * BAND_GAP;
    // Raised as far as needed for the last band to stay on screen.
    let rise =
        (FIRST_ITEM_Y + height - (SCREEN_HEIGHT - SCREEN_MARGIN)).max(0.0);
    let mut builder = ScreenUiBuilder::new(font.clone());
    let title_x = (width - font.measure_width(TITLE)) * 0.5;
    let title_id = builder.text(TITLE, [title_x, TITLE_Y - rise]);
    let mut items = Vec::new();
    let first_left = (width - total) * 0.5;
    let text_drop = text_drop(font, stripe);
    let mut band_top = FIRST_ITEM_Y - rise;
    for ((band, columns), rows) in
        COLUMNS.chunks(per_band).enumerate().zip(band_rows)
    {
        for (slot, actions) in columns.iter().enumerate() {
            let column = band * per_band + slot;
            let left = first_left + slot as f32 * (column_width + CURSOR_GAP);
            for (row, &action) in actions.iter().enumerate() {
                let y = band_top + row as f32 * ITEM_STEP;
                add_stripe(&mut builder, stripe, left, column_width, y);
                let label = labels
                    .iter()
                    .find(|(candidate, _)| *candidate == action)
                    .map_or_else(
                        || action.label().to_owned(),
                        |(_, text)| text.clone(),
                    );
                let label_id =
                    builder.text(&label, [left + TEXT_INSET, y + text_drop]);
                items.push(Item {
                    action,
                    label,
                    label_id,
                    column,
                    row,
                    left,
                    y,
                    width: column_width,
                });
            }
        }
        band_top += rows as f32 * ITEM_STEP + BAND_GAP;
    }
    let cursor_id = builder.text(">", [0.0, 0.0]);
    (builder.build(), title_id, items, cursor_id)
}

/// How far below an item's line its label starts, so that capitals sit in
/// the stripe's vertical middle.
fn text_drop(font: &ScreenFont, stripe: [Option<ScreenPicture>; 3]) -> f32 {
    let height = stripe
        .iter()
        .flatten()
        .map(|picture| f32::from(picture.height))
        .fold(0.0, f32::max);
    let height = if height > 0.0 { height } else { ITEM_STEP };
    (height - font.cap_height()) * 0.5 - STRIPE_TOP_OFFSET
}

fn column_len(column: usize) -> usize {
    COLUMNS.get(column).map_or(1, |actions| actions.len().max(1))
}

fn add_stripe(
    builder: &mut ScreenUiBuilder,
    [left, center, right]: [Option<ScreenPicture>; 3],
    bar_left: f32,
    width: f32,
    y: f32,
) {
    let top = y - STRIPE_TOP_OFFSET;
    let tiles = (width / STRIPE_TILE_WIDTH) as usize;
    if let Some(picture) = left {
        builder.picture(picture, [bar_left, top]);
    }
    if let Some(picture) = center {
        for tile in 1..tiles.saturating_sub(1) {
            let x = bar_left + tile as f32 * STRIPE_TILE_WIDTH;
            builder.picture(picture, [x, top]);
        }
    }
    if let Some(picture) = right {
        builder.picture(picture, [bar_left + width - STRIPE_TILE_WIDTH, top]);
    }
}

fn tile_ceil(width: f32) -> f32 {
    (width / STRIPE_TILE_WIDTH).ceil() * STRIPE_TILE_WIDTH
}

fn tile_floor(width: f32) -> f32 {
    (width / STRIPE_TILE_WIDTH).floor() * STRIPE_TILE_WIDTH
}
