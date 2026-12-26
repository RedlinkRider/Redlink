use redlink_render::FrameStatus;
use winit::keyboard::KeyCode;

use super::{
    IDLE_FRAME_DELAY,
    events::{
        KeyboardContext, KeyboardEvent, KeyboardRoute, classify_keyboard_route,
    },
    idle_frame_delay, simulation_runs,
};
use crate::menu::{MenuKind, MenuShortcut};

#[test]
fn only_frames_that_did_not_present_wait_before_the_next_one() {
    for status in [FrameStatus::Suspended, FrameStatus::Unavailable] {
        assert_eq!(idle_frame_delay(status), Some(IDLE_FRAME_DELAY));
    }
    for status in
        [FrameStatus::Presented, FrameStatus::Reconfigured, FrameStatus::Lost]
    {
        assert_eq!(idle_frame_delay(status), None);
    }
}

fn keyboard_event(code: Option<KeyCode>, pressed: bool) -> KeyboardEvent {
    KeyboardEvent { code, pressed, repeat: false, synthetic: false }
}

fn keyboard_context(
    has_scene: bool,
    menu: Option<MenuKind>,
    double_escape_quits: bool,
    mouse_captured: bool,
) -> KeyboardContext {
    KeyboardContext {
        has_scene,
        intermission: false,
        title: false,
        menu,
        double_escape_quits,
        mouse_captured,
        automap_open: false,
    }
}

#[test]
fn the_open_automap_takes_the_screen_size_keys_to_zoom() {
    let mut context = keyboard_context(true, None, false, true);
    let event = keyboard_event(Some(KeyCode::Equal), true);
    assert_eq!(
        classify_keyboard_route(event, context),
        KeyboardRoute::ChangeHudSize(1)
    );
    context.automap_open = true;
    assert_eq!(
        classify_keyboard_route(event, context),
        KeyboardRoute::ForwardGameplayKey {
            code: KeyCode::Equal,
            pressed: true
        }
    );
}

#[test]
fn scene_escape_opens_the_menu_before_mouse_capture_is_considered() {
    assert_eq!(
        classify_keyboard_route(
            keyboard_event(Some(KeyCode::Escape), true),
            keyboard_context(true, None, false, true),
        ),
        KeyboardRoute::OpenMenu(MenuKind::Doom),
    );
}

#[test]
fn escape_without_a_scene_releases_capture_or_closes_the_window() {
    let event = keyboard_event(Some(KeyCode::Escape), true);
    assert_eq!(
        classify_keyboard_route(
            event,
            keyboard_context(false, None, false, true),
        ),
        KeyboardRoute::ReleaseMouse,
    );
    assert_eq!(
        classify_keyboard_route(
            event,
            keyboard_context(false, None, false, false),
        ),
        KeyboardRoute::CloseWindow,
    );

    let repeated = KeyboardEvent { repeat: true, ..event };
    assert_eq!(
        classify_keyboard_route(
            repeated,
            keyboard_context(false, None, false, false),
        ),
        KeyboardRoute::Ignore,
    );
}

#[test]
fn escape_routes_by_active_menu_and_quit_setting() {
    let event = keyboard_event(Some(KeyCode::Escape), true);
    assert_eq!(
        classify_keyboard_route(
            event,
            keyboard_context(true, Some(MenuKind::Doom), false, false),
        ),
        KeyboardRoute::MenuKey(KeyCode::Escape),
    );
    assert_eq!(
        classify_keyboard_route(
            event,
            keyboard_context(true, Some(MenuKind::Doom), true, false),
        ),
        KeyboardRoute::CloseWindow,
    );
    assert_eq!(
        classify_keyboard_route(
            event,
            keyboard_context(true, Some(MenuKind::Debug), false, false),
        ),
        KeyboardRoute::CloseMenu,
    );
}

#[test]
fn menu_gating_consumes_releases_and_routes_admitted_presses() {
    let context = keyboard_context(true, Some(MenuKind::Doom), false, false);
    assert_eq!(
        classify_keyboard_route(
            keyboard_event(Some(KeyCode::ArrowDown), false),
            context,
        ),
        KeyboardRoute::Ignore,
    );
    assert_eq!(
        classify_keyboard_route(
            keyboard_event(Some(KeyCode::ArrowDown), true),
            context,
        ),
        KeyboardRoute::MenuKey(KeyCode::ArrowDown),
    );
    let synthetic = KeyboardEvent {
        synthetic: true,
        ..keyboard_event(Some(KeyCode::ArrowDown), true)
    };
    assert_eq!(
        classify_keyboard_route(synthetic, context),
        KeyboardRoute::Ignore,
    );
}

#[test]
fn app_shortcuts_precede_gameplay_and_unhandled_releases_are_forwarded() {
    assert_eq!(
        classify_keyboard_route(
            keyboard_event(Some(KeyCode::F12), true),
            keyboard_context(true, None, false, false),
        ),
        KeyboardRoute::OpenMenu(MenuKind::Debug),
    );
    assert_eq!(
        classify_keyboard_route(
            keyboard_event(Some(KeyCode::Minus), true),
            keyboard_context(true, None, false, false),
        ),
        KeyboardRoute::ChangeHudSize(-1),
    );
    assert_eq!(
        classify_keyboard_route(
            keyboard_event(Some(KeyCode::F11), true),
            keyboard_context(true, None, false, false),
        ),
        KeyboardRoute::CycleGamma,
    );
    assert_eq!(
        classify_keyboard_route(
            keyboard_event(Some(KeyCode::F8), true),
            keyboard_context(true, None, false, false),
        ),
        KeyboardRoute::ToggleMessages,
    );
    assert_eq!(
        classify_keyboard_route(
            keyboard_event(Some(KeyCode::Minus), true),
            keyboard_context(true, Some(MenuKind::Doom), false, false),
        ),
        KeyboardRoute::MenuKey(KeyCode::Minus),
    );
    assert_eq!(
        classify_keyboard_route(
            keyboard_event(Some(KeyCode::KeyW), false),
            keyboard_context(true, None, false, false),
        ),
        KeyboardRoute::ForwardGameplayKey {
            code: KeyCode::KeyW,
            pressed: false,
        },
    );
}

#[test]
fn function_keys_open_help_quit_and_toggle_detail_in_game_only() {
    let game = keyboard_context(true, None, false, true);
    let route = |code, context| {
        classify_keyboard_route(keyboard_event(Some(code), true), context)
    };
    assert_eq!(
        route(KeyCode::F1, game),
        KeyboardRoute::MenuShortcut(MenuShortcut::Help)
    );
    assert_eq!(route(KeyCode::F5, game), KeyboardRoute::ToggleDetail);
    assert_eq!(
        route(KeyCode::F10, game),
        KeyboardRoute::MenuShortcut(MenuShortcut::Quit)
    );
    let menu = keyboard_context(true, Some(MenuKind::Doom), false, false);
    assert_eq!(route(KeyCode::F10, menu), KeyboardRoute::MenuKey(KeyCode::F10));
}

#[test]
fn the_intermission_and_finale_keep_the_menu_and_function_keys() {
    let mut context = keyboard_context(false, None, false, false);
    context.intermission = true;
    let route = |code| {
        classify_keyboard_route(keyboard_event(Some(code), true), context)
    };
    assert_eq!(route(KeyCode::Escape), KeyboardRoute::OpenMenu(MenuKind::Doom));
    assert_eq!(
        route(KeyCode::F10),
        KeyboardRoute::MenuShortcut(MenuShortcut::Quit)
    );
    assert_eq!(route(KeyCode::F11), KeyboardRoute::CycleGamma);
    assert_ne!(route(KeyCode::F12), KeyboardRoute::OpenMenu(MenuKind::Debug));
    assert_eq!(
        route(KeyCode::F7),
        KeyboardRoute::MenuShortcut(MenuShortcut::EndGame)
    );
}

#[test]
fn any_key_on_the_title_screen_opens_the_menu() {
    let mut context = keyboard_context(false, None, false, false);
    context.title = true;
    let route = |code| {
        classify_keyboard_route(keyboard_event(Some(code), true), context)
    };
    for code in [KeyCode::Escape, KeyCode::Space, KeyCode::KeyW, KeyCode::F12] {
        assert_eq!(route(code), KeyboardRoute::OpenMenu(MenuKind::Doom));
    }
    assert_eq!(
        route(KeyCode::F1),
        KeyboardRoute::MenuShortcut(MenuShortcut::Help)
    );
    assert_eq!(route(KeyCode::F11), KeyboardRoute::CycleGamma);
    assert_eq!(route(KeyCode::F7), KeyboardRoute::EndGameRefused);
    assert_eq!(route(KeyCode::Equal), KeyboardRoute::OpenMenu(MenuKind::Doom));
    context.menu = Some(MenuKind::Doom);
    assert_eq!(
        classify_keyboard_route(
            keyboard_event(Some(KeyCode::Escape), true),
            context
        ),
        KeyboardRoute::MenuKey(KeyCode::Escape)
    );
}

#[test]
fn only_the_freeze_switch_an_open_menu_and_the_melt_stop_the_world() {
    assert!(simulation_runs(false, false, false));
    assert!(!simulation_runs(true, false, false));
    assert!(!simulation_runs(false, true, false));
    assert!(!simulation_runs(false, false, true));
}

#[test]
fn the_keybindings_page_lists_every_key_the_window_takes_in_a_game() {
    let mut listed = crate::menu::listed_keys("Game");
    listed.extend(crate::menu::listed_keys("Developer"));
    let context = keyboard_context(true, None, false, true);
    for code in [
        KeyCode::Escape,
        KeyCode::Equal,
        KeyCode::Minus,
        KeyCode::NumpadAdd,
        KeyCode::NumpadSubtract,
        KeyCode::F1,
        KeyCode::F2,
        KeyCode::F3,
        KeyCode::F4,
        KeyCode::F5,
        KeyCode::F6,
        KeyCode::F7,
        KeyCode::F8,
        KeyCode::F9,
        KeyCode::F10,
        KeyCode::F11,
        KeyCode::F12,
    ] {
        let route =
            classify_keyboard_route(keyboard_event(Some(code), true), context);
        let taken = !matches!(route, KeyboardRoute::ForwardGameplayKey { .. });
        assert_eq!(listed.contains(&code), taken, "{code:?}");
    }
}

#[test]
fn the_quicksave_keys_work_in_a_level_between_levels_and_at_the_title() {
    let game = keyboard_context(true, None, false, true);
    let mut intermission = keyboard_context(false, None, false, false);
    intermission.intermission = true;
    let mut title = keyboard_context(false, None, false, false);
    title.title = true;
    for context in [game, intermission, title] {
        for (code, route) in [
            (KeyCode::F6, KeyboardRoute::Quicksave),
            (KeyCode::F9, KeyboardRoute::Quickload),
        ] {
            let press = keyboard_event(Some(code), true);
            assert_eq!(classify_keyboard_route(press, context), route);
            let held = KeyboardEvent { repeat: true, ..press };
            let ignored = classify_keyboard_route(held, context);
            assert_eq!(ignored, KeyboardRoute::Ignore);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn loading_art_waits_for_the_deadline_and_the_worker() {
    use super::{ControlFlow, Duration, Instant, loading::artwork_wait};
    let start = Instant::now();
    let deadline = start + Duration::from_millis(150);
    for ready in [true, false] {
        assert_eq!(
            artwork_wait(start, deadline - Duration::from_millis(1), 0, ready),
            Some(ControlFlow::WaitUntil(deadline))
        );
    }
    assert_eq!(
        artwork_wait(start, deadline, 0, false),
        Some(ControlFlow::Wait)
    );
    assert_eq!(artwork_wait(start, deadline, 0, true), None);
    assert_eq!(artwork_wait(start, start, 2, true), None);
    assert_eq!(artwork_wait(start, start, 2, false), Some(ControlFlow::Wait));
}
