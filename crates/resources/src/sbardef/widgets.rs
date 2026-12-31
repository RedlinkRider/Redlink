//! The elements that version 1.2.0 adds.

use serde_json::Value;

use super::StatusBarElementKind;
use super::elements::font;
use super::reader::{Reader, flag, integer};
use crate::json_lump::{Object, number, tics};

/// A text that a status bar shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StatusBarText {
    /// One that the lump holds.
    Fixed(String),
    /// The title of the map.
    MapTitle,
    /// The label of the map, such as `MAP01`.
    MapLabel,
    /// Who made the map.
    MapAuthor,
}

/// A text that the game puts together.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StatusBarWidget {
    /// What the player just did or found.
    Message,
    /// The title of the map, over the automap.
    LevelTitle,
    /// What other players write.
    Chat,
    /// Kills, items and secrets.
    StatTotals,
    /// The time on the map.
    Time,
    /// Where the player is.
    Coordinates,
    /// How many pictures there are per second.
    FpsCounter,
    /// How much there is to draw.
    RenderStats,
    /// What the player pressed last.
    CommandHistory,
    /// How fast the player is.
    Speedometer,
    /// The title of the map, for a moment at its start.
    AnnounceLevelTitle,
}

impl StatusBarWidget {
    const ALL: [(&'static str, Self); 11] = [
        ("message", Self::Message),
        ("level_title", Self::LevelTitle),
        ("chat", Self::Chat),
        ("stat_totals", Self::StatTotals),
        ("time", Self::Time),
        ("coordinates", Self::Coordinates),
        ("fps_counter", Self::FpsCounter),
        ("render_stats", Self::RenderStats),
        ("command_history", Self::CommandHistory),
        ("speedometer", Self::Speedometer),
        ("announce_level_title", Self::AnnounceLevelTitle),
    ];

    /// The widget that the field `key` names.
    pub(super) fn read(fields: &Object, key: &str) -> Result<Self, String> {
        let name = fields.get(key).and_then(Value::as_str);
        let name = name.ok_or_else(|| format!("`{key}` needs a text"))?;
        Self::ALL
            .iter()
            .find(|(it, _)| it.eq_ignore_ascii_case(name))
            .map(|(_, widget)| *widget)
            .ok_or_else(|| format!("there is no component `{name}`"))
    }
}

/// What lies behind a small map.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MinimapBackground {
    /// Only the view.
    None,
    /// The view, darkened.
    Dark,
    /// Black.
    Black,
}

/// Reads what makes an element one of these kinds.
pub(super) fn kind(
    kind: &str,
    fields: &Object,
    reader: &Reader<'_>,
) -> Result<StatusBarElementKind, String> {
    Ok(match kind {
        "list" => StatusBarElementKind::List {
            horizontal: flag(fields, "horizontal")?,
            spacing: integer(fields, "spacing")?,
        },
        "string" => StatusBarElementKind::Text {
            text: text(fields)?,
            font: font(&reader.hud_fonts, fields)?,
        },
        "component" => StatusBarElementKind::Widget {
            widget: StatusBarWidget::read(fields, "type")?,
            font: font(&reader.hud_fonts, fields)?,
            vertical: flag(fields, "vertical")?,
            tics: match fields.get("duration") {
                None | Some(Value::Null) => None,
                Some(_) => Some(tics(number(fields, "duration")?)),
            },
        },
        "carousel" => StatusBarElementKind::Carousel,
        "minimap" => minimap(fields)?,
        _ => StatusBarElementKind::Canvas,
    })
}

fn text(element: &Object) -> Result<StatusBarText, String> {
    Ok(match element.get("type").and_then(Value::as_u64) {
        Some(0) => {
            let text = element.get("data").and_then(Value::as_str);
            StatusBarText::Fixed(text.ok_or("`data` needs a text")?.to_owned())
        }
        Some(1) => StatusBarText::MapTitle,
        Some(2) => StatusBarText::MapLabel,
        Some(3) => StatusBarText::MapAuthor,
        _ => return Err("`type` needs to be from 0 to 3".to_owned()),
    })
}

fn minimap(element: &Object) -> Result<StatusBarElementKind, String> {
    let length = |key| {
        let length = u16::try_from(integer(element, key)?).ok();
        let length = length.filter(|it| *it > 0);
        length.ok_or_else(|| format!("`{key}` needs a number above 0"))
    };
    let scale = match element.get("scale") {
        None | Some(Value::Null) => 1.0,
        Some(_) => number(element, "scale")?,
    };
    if scale <= 0.0 {
        return Err("`scale` needs a number above 0".to_owned());
    }
    Ok(StatusBarElementKind::Minimap {
        size: [length("width")?, length("height")?],
        background: match integer(element, "background")? {
            0 => MinimapBackground::None,
            1 => MinimapBackground::Dark,
            2 => MinimapBackground::Black,
            _ => return Err("`background` needs to be 0, 1 or 2".to_owned()),
        },
        scale,
    })
}
