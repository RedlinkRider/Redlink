use crate::{
    DebugMenu, DebugMenuAction, DebugMenuInput, ScreenFont, ScreenPicture,
    ScreenPictures,
};

fn font() -> ScreenFont {
    ScreenFont::from_glyphs([(
        'A',
        ScreenPicture { image: 0, width: 4, height: 8, offset: [0, 0] },
    )])
}

#[test]
fn click_selects_and_activates_the_hovered_item() {
    let mut menu = DebugMenu::new(font(), &ScreenPictures::default());
    let point = [160.0, 105.0];
    menu.cursor_moved(point);
    assert_eq!(menu.click(point), Some(DebugMenuAction::ToggleNoclip));
    assert_eq!(
        menu.input(DebugMenuInput::Activate),
        Some(DebugMenuAction::ToggleNoclip)
    );
}

#[test]
fn keyboard_selection_and_click_use_the_same_actions() {
    let mut menu = DebugMenu::new(font(), &ScreenPictures::default());
    assert_eq!(menu.input(DebugMenuInput::Next), None);
    assert_eq!(
        menu.input(DebugMenuInput::Activate),
        Some(DebugMenuAction::ToggleNoclip)
    );
    assert_eq!(menu.click([160.0, 105.0]), Some(DebugMenuAction::ToggleNoclip));
    assert_eq!(menu.click([10.0, 105.0]), None);
}

#[test]
fn the_ghost_monsters_item_toggles_and_quit_comes_last() {
    let mut menu = DebugMenu::new(font(), &ScreenPictures::default());
    assert_eq!(
        menu.click([160.0, 133.0]),
        Some(DebugMenuAction::ToggleGhostMonsters)
    );
    menu.show_ghost_monsters(false);
    assert_eq!(menu.input(DebugMenuInput::Next), None);
    assert_eq!(
        menu.input(DebugMenuInput::Activate),
        Some(DebugMenuAction::Quit)
    );
}
