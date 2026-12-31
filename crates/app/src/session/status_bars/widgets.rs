//! The game's own text, as the widgets of a status bar show it.

use redlink_resources::{
    StatusBarElement, StatusBarElementKind, StatusBarWidget as Widget,
};
use redlink_ui::{StatusBarCount, StatusBarPart, StatusBarValues};

use super::Shown;
use super::commands::CommandHistory;
use crate::session::overlay_text::clock;
use crate::settings::ShownText;

/// What widgets show besides the values of the player and the map.
#[derive(Clone, Debug, Default)]
pub(in crate::session) struct WidgetText {
    pub(in crate::session) shown: ShownText,
    pub(in crate::session) fps: u32,
    /// Where the camera is in map units, if that shows.
    pub(in crate::session) position: Option<[f32; 3]>,
    pub(in crate::session) renderer_shown: bool,
    /// The lines about the renderer.
    pub(in crate::session) renderer: String,
    pub(in crate::session) commands: CommandHistory,
}

/// Adds the widgets among `elements` to `found`, each one once.
pub(super) fn find_widgets(
    elements: &[StatusBarElement],
    found: &mut Vec<Widget>,
) {
    for element in elements {
        if let StatusBarElementKind::Widget { widget, .. } = &element.kind
            && !found.contains(widget)
        {
            found.push(*widget);
        }
        find_widgets(&element.children, found);
    }
}

impl WidgetText {
    /// The widgets that the settings hide, and those without anything to show
    /// in a game for one player.
    pub(super) fn hidden(&self) -> Vec<Widget> {
        let shown = self.shown;
        [
            (Widget::LevelTitle, shown.map_title),
            (Widget::StatTotals, shown.map_stats),
            (Widget::Time, shown.map_stats),
            (Widget::FpsCounter, shown.fps),
            (Widget::Coordinates, self.position.is_some()),
            (Widget::RenderStats, self.renderer_shown),
            (Widget::Chat, false),
            (Widget::CommandHistory, shown.last_commands),
            (Widget::Speedometer, shown.speed),
        ]
        .into_iter()
        .filter(|&(_, shows)| !shows)
        .map(|(widget, _)| widget)
        .collect()
    }

    /// What `widget` shows, if the settings do not hide it.
    pub(super) fn parts(
        &self,
        widget: Widget,
        title: &str,
        values: &StatusBarValues,
        shown: &Shown<'_>,
    ) -> Vec<StatusBarPart> {
        match widget {
            Widget::Message => shown.message.map(plain).into_iter().collect(),
            Widget::LevelTitle if shown.map_open => vec![plain(title)],
            Widget::StatTotals => vec![
                total("K: ", values.kills),
                total("I: ", values.items_found),
                total("S: ", values.secrets),
            ],
            Widget::Time => vec![plain(&clock(shown.level_tics))],
            Widget::FpsCounter => vec![plain(&self.fps.to_string())],
            Widget::Coordinates => ["X: ", "Y: ", "Z: "]
                .into_iter()
                .zip(self.position.into_iter().flatten())
                .map(|(label, value)| StatusBarPart {
                    label: label.to_owned(),
                    value: (value.round() as i32).to_string(),
                    green_label: true,
                    green_value: false,
                })
                .collect(),
            Widget::RenderStats => self.renderer.lines().map(plain).collect(),
            Widget::CommandHistory => {
                self.commands.lines().map(|line| plain(&line)).collect()
            }
            Widget::Speedometer => vec![StatusBarPart {
                label: format!("{:.0} ", shown.player.speed()),
                value: "UPS".to_owned(),
                green_label: false,
                green_value: true,
            }],
            _ => Vec::new(),
        }
    }
}

fn plain(value: &str) -> StatusBarPart {
    StatusBarPart { value: value.to_owned(), ..StatusBarPart::default() }
}

/// A count, which is green once everything is found.
fn total(label: &str, count: StatusBarCount) -> StatusBarPart {
    let StatusBarCount { found, all } = count;
    StatusBarPart {
        label: label.to_owned(),
        value: format!("{found}/{all}"),
        green_label: false,
        green_value: all > 0 && found >= all,
    }
}

#[cfg(test)]
mod tests;
