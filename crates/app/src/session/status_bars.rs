//! The status bars of a WAD, in place of Doom's.

use carousel::WeaponChange;
use redlink_definitions::Setting;
use redlink_engine::{PlayerBody, RuntimeLevel};
use redlink_render::ScreenSprite;
use redlink_resources::{
    LumpName, ResourceStore, StatusBar, StatusBarWidget, StatusBars as Bars,
    Translucency,
};
use redlink_ui::{
    Face, SCREEN_HEIGHT, ScreenPictures, StatusBarArt, StatusBarMinimap,
    StatusBarScene, StatusBarTitles, StatusBarValues,
};
use widgets::{WidgetText, find_widgets};

use super::hud_values::status_bar::{FoundCounts, MapFacts, status_bar_values};

mod carousel;
mod commands;
mod widgets;

/// The largest view size at which the first bar shows.
const FIRST_BAR_SIZE: u8 = 10;
/// The largest view size without a WAD's own bars.
pub(super) const LARGEST_VIEW_SIZE: u8 = 12;

/// Which bar a view size shows, counted from 0.
fn place(screen_blocks: u8) -> usize {
    screen_blocks.saturating_sub(FIRST_BAR_SIZE).into()
}

/// The largest view size with the mounted WADs. The bars after the third one
/// have sizes above the usual ones.
pub(super) fn largest_view_size(resources: &ResourceStore) -> u8 {
    let bars = resources.status_bars().map_or(0, |it| it.bars.len());
    let last = usize::from(FIRST_BAR_SIZE - 1) + bars;
    u8::try_from(last).unwrap_or(u8::MAX).clamp(LARGEST_VIEW_SIZE, 99)
}

/// The status bars of the last mounted `SBARDEF` lump on a map.
pub(super) struct StatusBars {
    bars: Bars,
    /// The widgets in each bar.
    widgets: Vec<Vec<StatusBarWidget>>,
    /// What they show besides the values.
    pub(super) text: WidgetText,
    art: StatusBarArt,
    map: MapFacts,
    titles: StatusBarTitles,
    found: FoundCounts,
    change: WeaponChange,
    /// The small map in the bar that was drawn last.
    pub(super) minimap: Option<StatusBarMinimap>,
}

/// What the bars can call `map`: its label is its marker, unless the WAD
/// gives it one or none.
fn titles(resources: &ResourceStore, map: LumpName) -> StatusBarTitles {
    let entry = resources.game_definitions().map_entry(map.as_str());
    let label = match entry.and_then(|it| it.label.as_ref()) {
        Some(Setting::Cleared) => String::new(),
        Some(Setting::Given(label)) => label.clone(),
        None => map.as_str().to_owned(),
    };
    let author = entry.and_then(|it| it.author.clone());
    StatusBarTitles {
        title: resources.map_title(map.as_str()).unwrap_or_default(),
        label,
        author: author.unwrap_or_default(),
    }
}

/// What a bar shows, and where.
pub(super) struct Shown<'a> {
    pub(super) level: &'a RuntimeLevel,
    pub(super) player: &'a PlayerBody,
    pub(super) level_tics: u32,
    /// How much of the next tic has passed, from 0 to 1.
    pub(super) part_of_tic: f32,
    pub(super) pictures: &'a ScreenPictures,
    pub(super) face: Face,
    pub(super) screen_width: f32,
    pub(super) map_open: bool,
    /// The newest game message.
    pub(super) message: Option<&'a str>,
}

impl StatusBars {
    /// Those for `map`; `None` if no WAD defines any. `mixing` says how a
    /// table mixes colors, or that of the game with `None`.
    pub(super) fn new(
        resources: &ResourceStore,
        pictures: &ScreenPictures,
        map: LumpName,
        mixing: impl Fn(Option<LumpName>) -> Option<Translucency>,
    ) -> Option<Self> {
        let bars = resources.status_bars()?.clone();
        let widgets = bars.bars.iter().map(|bar| {
            let mut found = Vec::new();
            find_widgets(&bar.elements, &mut found);
            found
        });
        Some(Self {
            widgets: widgets.collect(),
            text: WidgetText::default(),
            art: StatusBarArt::new(&bars, pictures, mixing),
            bars,
            map: MapFacts::new(resources, map),
            titles: titles(resources, map),
            found: FoundCounts::default(),
            change: WeaponChange::default(),
            minimap: None,
        })
    }

    /// The bar for a view size; `None` if the WAD has none for it.
    fn bar(&self, screen_blocks: u8) -> Option<&StatusBar> {
        self.bars.bars.get(place(screen_blocks))
    }

    /// The widgets in the bar for a view size, whether they show or not.
    pub(super) fn widgets(&self, screen_blocks: u8) -> &[StatusBarWidget] {
        self.widgets.get(place(screen_blocks)).map_or(&[], Vec::as_slice)
    }

    /// How many of the screen's 200 rows the bar for a view size takes from
    /// the view; `None` if the WAD has no bar for it.
    pub(super) fn height(&self, screen_blocks: u8) -> Option<u8> {
        let bar = self.bar(screen_blocks)?;
        let rows = if bar.fullscreen { 0 } else { bar.height };
        Some(u8::try_from(rows).unwrap_or(u8::MAX))
    }

    /// Draws the bar for a view size and returns its top; `None` if the WAD
    /// has no bar for it.
    pub(super) fn append(
        &mut self,
        sprites: &mut Vec<ScreenSprite>,
        screen_blocks: u8,
        shown: &Shown<'_>,
    ) -> Option<f32> {
        let height = self.height(screen_blocks)?;
        self.found.count(shown.level, shown.level_tics);
        let hidden_widgets = self.text.hidden();
        let values = StatusBarValues {
            hidden_widgets,
            ..status_bar_values(
                shown.level,
                shown.player,
                self.map,
                self.found,
                shown.map_open,
            )
        };
        let widgets: Vec<_> = self
            .widgets(screen_blocks)
            .iter()
            .filter(|widget| !values.hidden_widgets.contains(widget))
            .map(|&widget| {
                let title = &self.titles.title;
                (widget, self.text.parts(widget, title, &values, shown))
            })
            .collect();
        let carousel = self.change.carousel(
            shown.level.definitions(),
            shown.player.inventory(),
            shown.level_tics as f32 + shown.part_of_tic,
            shown.map_open || !shown.player.is_alive(),
        );
        let scene = StatusBarScene {
            art: &self.art,
            pictures: shown.pictures,
            values: &values,
            titles: &self.titles,
            widgets: &widgets,
            carousel: &carousel,
            level_tics: shown.level_tics,
            face: shown.face,
            screen_width: shown.screen_width,
        };
        self.minimap = scene.append(sprites, self.bar(screen_blocks)?);
        Some(SCREEN_HEIGHT - f32::from(height))
    }
}

#[cfg(test)]
mod tests;
