use redlink_engine::{PlayerBody, TicCommand};
use redlink_ui::{Face, ScreenPictures};

use super::*;
use crate::session::hud_values::recorded::level;

const EVERYTHING: ShownText = ShownText {
    fps: true,
    map_title: true,
    map_stats: true,
    speed: true,
    last_commands: true,
};

/// The parts of a widget, one after the other, with `*` before green ones.
fn text(text: &WidgetText, widget: Widget, map_open: bool) -> Vec<String> {
    let level = level();
    let shown = Shown {
        player: &PlayerBody::spawn(&level).unwrap(),
        level: &level,
        level_tics: 35 * 83,
        part_of_tic: 0.0,
        pictures: &ScreenPictures::default(),
        face: Face::Dead,
        screen_width: 320.0,
        map_open,
        message: Some("Picked up a clip."),
    };
    let values = StatusBarValues {
        kills: StatusBarCount { found: 3, all: 20 },
        items_found: StatusBarCount { found: 5, all: 5 },
        ..StatusBarValues::default()
    };
    let green = |is_green| if is_green { "*" } else { "" };
    text.parts(widget, "Entryway", &values, &shown)
        .iter()
        .map(|it| {
            let marks = [green(it.green_label), green(it.green_value)];
            format!("{}{}{}{}", marks[0], it.label, marks[1], it.value)
        })
        .collect()
}

#[test]
fn widgets_show_the_text_of_the_game() {
    let mut commands = CommandHistory::default();
    commands.add(&[TicCommand { turn: 640, ..TicCommand::default() }]);
    let widgets = WidgetText {
        commands,
        shown: EVERYTHING,
        fps: 60,
        position: Some([-0.4, 1056.6, 41.0]),
        renderer_shown: true,
        renderer: "Vulkan\n9 draws".to_owned(),
    };
    for (widget, expected) in [
        (Widget::Message, &["Picked up a clip."][..]),
        (Widget::LevelTitle, &["Entryway"]),
        // Without any secrets there is nothing to complete.
        (Widget::StatTotals, &["K: 3/20", "I: *5/5", "S: 0/0"]),
        (Widget::Time, &["00:01:23"]),
        (Widget::FpsCounter, &["60"]),
        (Widget::Coordinates, &["*X: 0", "*Y: 1057", "*Z: 41"]),
        (Widget::RenderStats, &["Vulkan", "9 draws"]),
        (Widget::CommandHistory, &["TL640"]),
        (Widget::Speedometer, &["0 *UPS"]),
        (Widget::Chat, &[]),
    ] {
        assert_eq!(text(&widgets, widget, true), expected, "{widget:?}");
    }
    assert!(text(&widgets, Widget::LevelTitle, false).is_empty());
}

#[test]
fn the_settings_decide_which_widgets_show() {
    let mut widgets = WidgetText::default();
    let of_settings = [
        Widget::LevelTitle,
        Widget::StatTotals,
        Widget::Time,
        Widget::FpsCounter,
        Widget::Coordinates,
        Widget::RenderStats,
        Widget::CommandHistory,
        Widget::Speedometer,
    ];
    let hidden = |text: &WidgetText| {
        let hidden = text.hidden();
        of_settings.map(|widget| hidden.contains(&widget))
    };
    assert_eq!(
        hidden(&widgets),
        [false, true, true, false, true, true, true, true]
    );
    widgets.shown = EVERYTHING;
    widgets.position = Some([0.0; 3]);
    widgets.renderer_shown = true;
    assert_eq!(hidden(&widgets), [false; 8]);
}
