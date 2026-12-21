use super::super::MapNamingScheme;
use super::classic::{MOUSE_SENSITIVITY, SCREEN_SIZE};
use super::*;

const LAST_VISIBLE_ROW: usize = VISIBLE_ROWS - 1;
fn menu() -> DoomMenu {
    let pictures = ScreenPictures::default();
    DoomMenu::new(
        &pictures,
        pictures.font(),
        vec![1],
        MapNamingScheme::Episodes,
    )
}

#[test]
fn options_opens_general_and_escape_returns_to_the_parent() {
    let mut menu = menu();
    menu.key(KeyCode::KeyO);
    assert_eq!(menu.page, DoomMenuPage::Options);
    assert_eq!(menu.key(KeyCode::Enter), None);
    assert_eq!(menu.options.category.label(), "General Settings");
    menu.key(KeyCode::Escape);
    assert_eq!(menu.page, DoomMenuPage::Options);
    menu.key(KeyCode::Escape);
    assert_eq!(menu.page, DoomMenuPage::Main);
}

#[test]
fn sliders_step_with_the_arrows_and_enter_steps_right() {
    let mut menu = menu();
    open_category(&mut menu, "HUD Settings");
    assert_eq!(
        menu.key(KeyCode::ArrowLeft),
        Some(MenuAction::ChangeScreenSize { larger: false })
    );
    menu.key(KeyCode::Backspace);
    open_category(&mut menu, "Mouse Controls");
    assert_eq!(
        menu.key(KeyCode::Enter),
        Some(MenuAction::ChangeMouseSensitivity { faster: true })
    );
    assert_eq!(next_screen_blocks(12, false), 11);
    assert_eq!(next_screen_blocks(11, true), 11);
    assert_eq!(next_screen_blocks(2, true), 3);
    menu.options.screen_blocks = 12;
    menu.options.mouse_sensitivity = 9;
    assert_eq!(menu.options.slider(SCREEN_SIZE), (8, 9));
    assert_eq!(menu.options.slider(MOUSE_SENSITIVITY), (9, 10));
}

fn open_compatibility(menu: &mut DoomMenu) {
    open_category(menu, COMPATIBILITY_LABEL);
}

fn open_category(menu: &mut DoomMenu, name: &str) {
    menu.open_options();
    let row =
        CATEGORIES.iter().position(|entry| entry.label() == name).unwrap();
    menu.click([LIST_LEFT, row_y(row)]);
    assert_eq!(menu.options.category.label(), name);
}

#[test]
fn scrolling_keeps_the_pointer_and_hit_test_on_the_same_row() {
    let mut menu = menu();
    menu.open_options();
    menu.options.category =
        Entry::Category("Long fixture", &[Entry::ComingSoon; 50]);
    menu.options.parent_selection = Some((0, 0));
    assert_eq!(
        menu.option_at([LIST_LEFT, row_y(LAST_VISIBLE_ROW)]),
        Some(LAST_VISIBLE_ROW)
    );
    menu.scroll_options(true);
    assert_eq!(menu.options.first_visible, 1);
    assert_eq!(menu.option_at([LIST_LEFT, LIST_TOP]), Some(1));
    menu.key(KeyCode::ArrowUp);
    assert_eq!(menu.options.first_visible, 0);
    menu.key(KeyCode::ArrowUp);
    let last_scroll = menu.options.max_scroll();
    let last_row = menu.options.entries().len() - 1;
    assert_eq!(menu.options.first_visible, last_scroll);
    assert_eq!(
        menu.option_at([LIST_LEFT, row_y(LAST_VISIBLE_ROW)]),
        Some(last_row)
    );
    assert_eq!(menu.key(KeyCode::Enter), None);
    assert_eq!(menu.options.category.label(), "Long fixture");
    menu.key(KeyCode::Escape);
    assert_eq!(menu.options.category.label(), "Options");
    assert_eq!(menu.options.first_visible, 0);
    menu.key(KeyCode::Enter);
    assert_eq!(menu.options.category.label(), "General Settings");
    assert_eq!(menu.options.first_visible, 0);
}

#[test]
fn scrollbar_is_hidden_when_all_visible_rows_fit() {
    let mut menu = menu();
    menu.options.category =
        Entry::Category("Exactly visible", &[Entry::ComingSoon; VISIBLE_ROWS]);
    menu.options.scrollbar_track =
        Some(ScreenPicture { image: 0, width: 8, height: 128, offset: [0; 2] });
    menu.options.scrollbar_thumb =
        Some(ScreenPicture { image: 1, width: 5, height: 11, offset: [0; 2] });
    let mut sprites = Vec::new();
    menu.options.append_scrollbar(320.0, &mut sprites);
    assert!(sprites.is_empty());
    assert!(!menu.click_scrollbar([319.0, 100.0]));
}

#[test]
fn settings_appear_once_in_each_of_their_categories() {
    let expected = [
        ("Sound Volume", Setting::Volume(crate::settings::Volume::Master)),
        ("Sound Volume", Setting::Volume(crate::settings::Volume::Music)),
        ("Sound Volume", Setting::Volume(crate::settings::Volume::Effects)),
        ("General Settings", Setting::Messages),
        ("Mouse Controls", Setting::MouseSensitivity),
        ("Mouse Controls", Setting::Mouselook),
        ("Mouse Controls", Setting::Lookstrafe),
        ("Mouse Controls", Setting::DoubleClickUse),
        ("Mouse Controls", Setting::InvertMouse),
        ("Gameplay", Setting::AlwaysRun),
        ("Display Options", Setting::FieldOfView),
        #[cfg(not(target_arch = "wasm32"))]
        ("Display Options", Setting::WindowSize),
        ("Video Settings", Setting::Gamma),
        ("Display Options", Setting::ScreenMelt),
        ("Video Settings", Setting::Vsync),
        ("Display Options", Setting::StretchSky),
        ("Display Options", Setting::DynamicSky),
        ("HUD Settings", Setting::HudSize),
        ("HUD Settings", Setting::Messages),
        ("HUD Settings", Setting::ShowText(TextOption::Fps)),
        ("Automap Display", Setting::ShowText(TextOption::MapStats)),
        ("Automap Display", Setting::ShowText(TextOption::MapTitle)),
        ("Player Settings", Setting::PlayerName),
    ];

    for (category_label, setting) in expected {
        let matches = CATEGORIES.iter().filter_map(|entry| match entry {
            Entry::Category(label, entries) if *label == category_label => {
                Some(entries.iter().filter(|entry| {
                    matches!(entry, Entry::Setting(_, actual) if *actual == setting)
                }).count())
            }
            _ => None,
        }).sum::<usize>();
        assert_eq!(
            matches, 1,
            "{setting:?} should appear once in {category_label}"
        );
    }

    let total = CATEGORIES
        .iter()
        .map(|entry| match entry {
            Entry::Category(_, entries) => entries
                .iter()
                .filter(|entry| matches!(entry, Entry::Setting(..)))
                .count(),
            _ => 0,
        })
        .sum::<usize>();
    let accessibility =
        accessibility::ROWS.iter().filter(|entry| entry.selectable()).count();
    #[cfg(feature = "devtools")]
    let dev = dev::ROWS.iter().filter(|entry| entry.selectable()).count();
    #[cfg(not(feature = "devtools"))]
    let dev = 0;
    assert_eq!(
        total,
        expected.len() + COMPATIBILITY.len() + accessibility + dev
    );
}

#[test]
fn vertical_sync_toggles_only_towards_the_other_state() {
    let mut menu = menu();
    menu.options.vsync = true;
    assert_eq!(menu.options.value(Setting::Vsync), "ON");
    assert_eq!(menu.options.adjust(Setting::Vsync, true, false), None);
    assert_eq!(
        menu.options.adjust(Setting::Vsync, false, false),
        Some(MenuAction::ToggleVsync)
    );
    assert_eq!(
        menu.options.adjust(Setting::Vsync, true, true),
        Some(MenuAction::ToggleVsync)
    );
    menu.options.vsync = false;
    assert_eq!(menu.options.value(Setting::Vsync), "OFF");
}

#[test]
fn gamma_steps_both_ways_and_wraps() {
    let mut menu = menu();
    assert_eq!(menu.options.value(Setting::Gamma), "OFF");
    menu.options.gamma = 4;
    assert_eq!(menu.options.value(Setting::Gamma), "4");
    for brighter in [false, true] {
        assert_eq!(
            menu.options.adjust(Setting::Gamma, brighter, false),
            Some(MenuAction::ChangeGamma { brighter })
        );
    }
    assert_eq!(next_gamma(0, true), 1);
    assert_eq!(next_gamma(4, true), 0);
    assert_eq!(next_gamma(0, false), 4);
    assert_eq!(next_gamma(4, false), 3);
}

#[test]
fn compatibility_options_return_typed_toggle_actions() {
    let mut menu = menu();
    open_compatibility(&mut menu);
    for (row, entry) in COMPATIBILITY.iter().enumerate() {
        let Entry::Setting(_, Setting::Compatibility(option)) = entry else {
            panic!("compatibility rows must be switches");
        };
        menu.select_option(row);
        assert_eq!(
            menu.key(KeyCode::Enter),
            Some(MenuAction::ToggleCompatibility(*option))
        );
    }
    assert_eq!(COMPATIBILITY.len(), 10);
    assert_eq!(
        COMPATIBILITY.iter().map(|entry| entry.label()).collect::<Vec<_>>(),
        vec![
            "Arch-vile Ghosts",
            "Hitscan Blockmap Misses",
            "Blocklink Misses",
            "Infinitely Tall Things",
            "Sky Under Invulnerability",
            "Hall of Mirrors",
            "Positive Movement Splitting",
            "Monster Telefrags on MAP30",
            "Lost Soul Limit",
            "Sounds Cut on Removal",
        ]
    );
}

#[test]
fn menu_state_updates_compatibility_and_ghost_switch_actions() {
    let pictures = ScreenPictures::default();
    let mut menu = super::super::MenuController::new(
        &pictures,
        Vec::new(),
        MapNamingScheme::Episodes,
        320.0,
    );
    let flags = redlink_definitions::CompatibilityFlags::DEFAULT;
    menu.show_compatibility(flags);
    menu.show_ghost_monsters(false);

    let option = CompatibilityOption::GhostMonsters;
    let setting = Setting::Compatibility(option);
    assert_eq!(menu.doom.options.adjust(setting, false, false), None);
    assert_eq!(
        menu.doom.options.adjust(setting, true, false),
        Some(MenuAction::ToggleCompatibility(option))
    );
    menu.show_ghost_monsters(true);
    assert_eq!(
        menu.doom.options.adjust(setting, false, false),
        Some(MenuAction::ToggleCompatibility(option))
    );
    assert_eq!(menu.doom.options.adjust(setting, true, false), None);
}

#[test]
fn compatibility_descriptions_are_neutral_and_follow_selection() {
    let descriptions = COMPATIBILITY.iter().map(|entry| {
        let Entry::Setting(_, Setting::Compatibility(option)) = entry else {
            panic!("compatibility rows must be switches");
        };
        let description = compatibility_description(*option);
        assert!(!description.starts_with("ON"));
        assert!(!description.starts_with("OFF"));
        assert!(!description.is_empty());
        description
    });
    assert_eq!(descriptions.count(), 10);

    let mut menu = menu();
    open_compatibility(&mut menu);
    menu.click([WIDE_LABEL_LEFT, row_y(2)]);
    assert_eq!(menu.options.selection, 2);
    let description = selected_description(&menu).join(" ");
    assert!(description.contains("wide monsters"));
}

fn selected_description(menu: &DoomMenu) -> &[String] {
    described(&menu.options.descriptions, menu.options.selected_entry())
}

#[test]
fn accessibility_rows_change_their_option_and_describe_it() {
    let mut menu = menu();
    open_category(&mut menu, accessibility::LABEL);
    assert_eq!(menu.options.selection, 1);
    for entry in accessibility::ROWS.iter().filter(|row| row.selectable()) {
        let selected = menu.options.selected_entry().unwrap();
        let Entry::Setting(label, Setting::Accessibility(option)) = selected
        else {
            panic!("accessibility rows must be accessibility settings");
        };
        assert_eq!(label, entry.label());
        assert!(!menu.options.value(Setting::Accessibility(option)).is_empty());
        assert!(!selected_description(&menu).is_empty());
        let on = menu.options.accessibility.switch(option);
        for (key, increase) in
            [(KeyCode::ArrowLeft, false), (KeyCode::ArrowRight, true)]
        {
            let action = (on != Some(increase)).then_some(
                MenuAction::ChangeAccessibility { option, increase },
            );
            assert_eq!(menu.key(key), action);
        }
        let increase = !on.unwrap_or(false);
        assert_eq!(
            menu.key(KeyCode::Enter),
            Some(MenuAction::ChangeAccessibility { option, increase })
        );
        menu.key(KeyCode::ArrowDown);
    }
    assert_eq!(menu.options.selection, 1);
}

#[cfg(feature = "devtools")]
#[test]
fn dev_settings_toggle_and_show_their_switch() {
    let mut menu = menu();
    open_category(&mut menu, dev::LABEL);
    for _ in dev::ROWS.iter().filter(|entry| entry.selectable()) {
        let Some(Entry::Setting(_, Setting::Dev(option))) =
            menu.options.selected_entry()
        else {
            panic!("dev rows must be dev settings");
        };
        assert_eq!(menu.options.value(Setting::Dev(option)), "OFF");
        assert!(!selected_description(&menu).is_empty());
        assert_eq!(
            menu.key(KeyCode::Enter),
            Some(MenuAction::ToggleDev(option))
        );
        menu.key(KeyCode::ArrowDown);
    }
    menu.options.freeze = true;
    menu.options.dev.hide_weapon = true;
    for (option, value) in [
        (DevOption::Freeze, "ON"),
        (DevOption::HideWeapon, "ON"),
        (DevOption::FreeFlight, "OFF"),
    ] {
        assert_eq!(menu.options.value(Setting::Dev(option)), value);
    }
}

#[test]
fn mouse_category_reuses_the_existing_sensitivity_action() {
    let mut menu = menu();
    menu.key(KeyCode::KeyO);
    menu.click([LIST_LEFT, row_y(1)]);
    assert_eq!(menu.options.category.label(), "Keybindings");
    menu.key(KeyCode::Backspace);
    menu.click([LIST_LEFT, row_y(3)]);
    assert_eq!(menu.options.category.label(), "Controller Setup");
    menu.key(KeyCode::Backspace);
    menu.click([LIST_LEFT, row_y(2)]);
    assert_eq!(menu.options.category.label(), "Mouse Controls");
    assert_eq!(
        menu.key(KeyCode::ArrowLeft),
        Some(MenuAction::ChangeMouseSensitivity { faster: false })
    );
    menu.key(KeyCode::Backspace);
    assert_eq!(menu.options.category.label(), "Options");
    assert_eq!(menu.options.selection, 2);
}

#[test]
fn native_scrollbar_stays_inside_the_window_at_every_scroll_offset() {
    let rail =
        ScreenPicture { image: 0, width: 8, height: 128, offset: [3, 123] };
    let knob =
        ScreenPicture { image: 1, width: 5, height: 11, offset: [-1, 2] };
    let mut menu = menu();
    menu.options.scrollbar_track = Some(rail);
    menu.options.scrollbar_thumb = Some(knob);
    menu.open_options();
    menu.options.category =
        Entry::Category("Long fixture", &[Entry::ComingSoon; 50]);
    let last = menu.options.max_scroll();

    for viewport_width in [320.0, 426.0, 220.0] {
        menu.viewport_width = viewport_width;
        let right = scrollbar_right(viewport_width);
        let x = right - 1.0;
        let left = right - f32::from(knob.width);
        assert!(!menu.click_scrollbar([right, 199.0]));
        assert!(!menu.click_scrollbar([left - 1.0, 199.0]));
        assert!(menu.click_scrollbar([x, 199.0]));
        assert_eq!(menu.options.first_visible, last);
        assert!(menu.click_scrollbar([x, 1.0]));
        assert_eq!(menu.options.first_visible, 0);

        let mut previous_y = 0.0;
        for first in 0..=last {
            let mut sprites = Vec::new();
            menu.options.append_scrollbar(viewport_width, &mut sprites);
            let (thumb, track) = sprites.split_last().unwrap();
            assert_eq!(
                track.len(),
                usize::from(SCREEN_HEIGHT.div_ceil(rail.height))
            );
            for (tile, sprite) in track.iter().enumerate() {
                assert_eq!(sprite.image, rail.image);
                assert_eq!(
                    sprite.position,
                    [left, tile as f32 * f32::from(rail.height)]
                );
                assert_eq!(sprite.scale, [1.0, 1.0]);
            }
            assert_eq!(thumb.image, knob.image);
            assert_eq!(thumb.scale, [1.0, 1.0]);
            assert_eq!(thumb.position[0], left);
            let y = thumb.position[1];
            let bottom = f32::from(SCREEN_HEIGHT - knob.height);
            assert!((previous_y..=bottom).contains(&y));
            if first == 0 {
                assert_eq!(y, 0.0);
            }
            if first == last {
                assert_eq!(y, bottom);
            }
            previous_y = y;
            menu.scroll_options(true);
        }
        assert_eq!(menu.options.first_visible, last);
    }
}

#[test]
fn selected_text_uses_gold_translation_and_rows_are_a_glyph_pixel_apart() {
    let pictures = ScreenPictures::default();
    let font = ScreenFont::from_glyphs((b'!'..=b'~').map(|code| {
        (
            char::from(code),
            ScreenPicture {
                image: u32::from(code),
                width: 5,
                height: 7,
                offset: [0; 2],
            },
        )
    }));
    let mut menu =
        DoomMenu::new(&pictures, font, vec![1], MapNamingScheme::Episodes);
    menu.open_options();
    menu.choose_option();
    let mut sprites = Vec::new();
    menu.append_options_sprites(&mut sprites);
    let at = |row| {
        sprites.iter().filter(move |sprite| {
            (sprite.position[1] - row_y(row)).abs() < 0.001
        })
    };
    assert!(at(0).any(|sprite| sprite.image == u32::from(b'>')));
    assert!(at(0).any(|sprite| sprite.position[0] > VALUE_RIGHT - 20.0));
    assert!(at(0).all(|sprite| sprite.shade == SELECTED_SHADE));
    assert!(at(1).all(|sprite| sprite.shade == ScreenShade::Plain));
    let glyph = at(0).next().unwrap();
    let gap = ROW_STEP - 7.0 * glyph.scale[1];
    assert!((gap - glyph.scale[1]).abs() < 0.001);
}

#[test]
fn categories_without_settings_yet_say_coming_soon() {
    let coming_soon: Vec<_> = CATEGORIES
        .iter()
        .filter(|entry| {
            matches!(entry, Entry::Category(_, [Entry::ComingSoon]))
        })
        .map(|entry| entry.label())
        .collect();
    assert_eq!(coming_soon, ["Controller Setup"]);
    let mut menu = menu();
    open_category(&mut menu, "Controller Setup");
    assert_eq!(menu.options.entries().len(), 1);
    assert_eq!(menu.key(KeyCode::Enter), None);
    assert_eq!(menu.key(KeyCode::ArrowRight), None);
    assert_eq!(menu.options.category.label(), "Controller Setup");
}

#[test]
fn the_fps_and_automap_settings_toggle_towards_the_other_state() {
    let menu = menu();
    for (option, enabled) in [
        (TextOption::Fps, true),
        (TextOption::MapTitle, true),
        (TextOption::MapStats, false),
    ] {
        let setting = Setting::ShowText(option);
        let action = MenuAction::ToggleText(option);
        assert_eq!(menu.options.value(setting), on_off(enabled));
        assert_eq!(menu.options.adjust(setting, enabled, false), None);
        assert_eq!(
            menu.options.adjust(setting, !enabled, false),
            Some(action.clone())
        );
        assert_eq!(menu.options.adjust(setting, true, true), Some(action));
    }
}

#[test]
fn the_player_name_is_typed_kept_and_dropped() {
    let mut menu = menu();
    open_category(&mut menu, "Player Settings");
    assert_eq!(menu.options.value(Setting::PlayerName), "Player");
    menu.key(KeyCode::Enter);
    assert_eq!(menu.options.value(Setting::PlayerName), "Player_");
    for _ in 0..8 {
        menu.options.name_key(Some(KeyCode::Backspace), Some("\u{8}"));
    }
    menu.options.name_key(Some(KeyCode::KeyO), Some("\u{151}"));
    menu.options.name_key(Some(KeyCode::Space), Some(" "));
    menu.options.name_key(None, Some("x"));
    menu.cursor_moved([WIDE_LABEL_LEFT, row_y(0)]);
    assert_eq!(menu.options.value(Setting::PlayerName), "? x_");
    assert_eq!(
        menu.options.name_key(Some(KeyCode::Enter), Some("\r")),
        Some(MenuAction::SetPlayerName("\u{151} x".to_owned()))
    );

    menu.key(KeyCode::Enter);
    menu.options.name_key(Some(KeyCode::KeyX), Some("x"));
    assert_eq!(menu.options.name_key(Some(KeyCode::Escape), None), None);
    assert_eq!(menu.options.value(Setting::PlayerName), "Player");

    menu.options.name_edit = Some("  ".to_owned());
    assert_eq!(menu.click([0.0; 2]), None);
    assert!(menu.options.name_edit.is_none());
}

#[test]
fn the_longest_player_name_stays_clear_of_its_label() {
    let pictures = ScreenPictures::default();
    let font = ScreenFont::from_glyphs((b'!'..=b'~').map(|code| {
        let picture = ScreenPicture {
            image: u32::from(code),
            width: 9,
            height: 7,
            offset: [0; 2],
        };
        (char::from(code), picture)
    }));
    let mut menu = DoomMenu::new(
        &pictures,
        font.clone(),
        vec![1],
        MapNamingScheme::Episodes,
    );
    open_category(&mut menu, "Player Settings");
    menu.key(KeyCode::Enter);
    menu.options.name_key(None, Some(&"W".repeat(50)));
    let value = menu.options.value(Setting::PlayerName);
    assert_eq!(value.len(), PLAYER_NAME_LENGTH + 1);
    let scale = menu.options.text_scale;
    let label_right =
        WIDE_LABEL_LEFT + font.measure_width("Player Name") * scale;
    let value_left = WIDE_VALUE_RIGHT - font.measure_width(&value) * scale;
    assert!(value_left > label_right, "{value_left} {label_right}");
}

#[test]
fn bound_actions_are_listed_except_the_free_flight_camera() {
    for (key, actions) in crate::window::input::DEFAULT_BINDINGS {
        for action in *actions {
            let rows = keybindings::ROWS.iter().filter(
                |entry| matches!(entry, Entry::Action(_, listed) if listed == action),
            );
            let free_flight = matches!(
                action,
                redlink_input::Action::ToggleNoclip
                    | redlink_input::Action::Up
                    | redlink_input::Action::Down
            );
            let expected = usize::from(!free_flight);
            assert_eq!(rows.count(), expected, "{key:?} {action:?}");
        }
    }
}

#[test]
fn keybinding_rows_name_their_keys() {
    let value = |label| {
        let mut rows = keybindings::ROWS.iter().copied();
        let row = rows.find(|row| row.label() == label).unwrap();
        keybindings::value(row, &crate::bindings::Bindings::default(), None)
    };
    assert_eq!(value("Move Forward"), "W, Up Arrow");
    assert_eq!(value("Use"), "Space, E");
    assert_eq!(value("Attack"), "Left Ctrl, Left Mouse");
    assert_eq!(value("Weapon Slot 3"), "3");
    assert_eq!(value("Larger View"), "=, Keypad +");
    assert_eq!(value("Debug Menu"), "F12");
    assert_eq!(value("Select in Menu"), "Left Button");
}

#[test]
fn only_action_rows_start_rebinding_and_selection_skips_headings() {
    let mut menu = menu();
    open_category(&mut menu, "Keybindings");
    let selectable =
        keybindings::ROWS.iter().filter(|entry| entry.selectable()).count();
    assert_eq!(menu.options.selection, 1);
    assert_eq!(menu.option_at([WIDE_LABEL_LEFT, row_y(0)]), None);
    for _ in 0..selectable {
        let expected = match keybindings::ROWS[menu.options.selection] {
            super::Entry::Action(_, action) => {
                Some(MenuAction::BeginRebind(action))
            }
            _ => None,
        };
        assert_eq!(menu.key(KeyCode::Enter), expected);
        for key in [KeyCode::ArrowLeft, KeyCode::ArrowRight] {
            assert_eq!(menu.key(key), None);
        }
        assert_eq!(menu.options.category.label(), "Keybindings");
        assert!(menu.options.selectable(menu.options.selection));
        menu.key(KeyCode::ArrowDown);
    }
    assert_eq!((menu.options.selection, menu.options.first_visible), (1, 0));
    menu.key(KeyCode::ArrowUp);
    assert_eq!(menu.options.selection, keybindings::ROWS.len() - 1);
    assert_eq!(menu.options.first_visible, menu.options.max_scroll());
    for forward in [false, true] {
        for _ in 0..keybindings::ROWS.len() {
            menu.scroll_options(forward);
            let row = menu.options.selection - menu.options.first_visible;
            assert!(row < VISIBLE_KEYBINDINGS);
            assert!(menu.options.selectable(menu.options.selection));
        }
    }
}

#[test]
fn the_rebinding_notice_stays_clear_of_the_keybinding_rows() {
    let font = ScreenFont::from_glyphs((b'!'..=b'~').map(|code| {
        let picture = ScreenPicture {
            image: u32::from(code),
            width: 8,
            height: 7,
            offset: [0; 2],
        };
        (char::from(code), picture)
    }));
    let mut menu = DoomMenu::new(
        &ScreenPictures::default(),
        font,
        vec![1],
        MapNamingScheme::Episodes,
    );
    open_category(&mut menu, "Keybindings");
    let lines = menu.options.keybindings_notice.len();
    assert!(lines > 0);
    let notice_top = DESCRIPTION_BOTTOM - lines as f32 * DESCRIPTION_LINE_STEP;
    assert!(row_y(VISIBLE_KEYBINDINGS) < notice_top);
    let mut sprites = Vec::new();
    menu.append_options_sprites(&mut sprites);
    let drawn = sprites.iter().filter(|s| s.position[1] >= notice_top).count();
    let letters = keybindings::NOTICE.chars().filter(|c| *c != ' ').count();
    assert_eq!(drawn, letters);
}
