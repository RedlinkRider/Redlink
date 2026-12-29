use std::ffi::OsString;
use std::path::PathBuf;

use super::controls::{Camera, CameraViews, NoclipController, tic_input};
use super::startup::select_map_name;
use super::*;
use crate::menu::{
    MenuAction, MenuController, MenuKind, MenuShortcut, SaveMessage,
};
use crate::screen::ScreenPictures;
use crate::window::input::WindowInput;
use glam::Vec3;
use redlink_definitions::{GameDefinitions, MapNamingScheme};
use redlink_input::{Action, CameraInput, HeldMovement};
use redlink_resources::{LumpName, ResourceStore};
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

fn parse(arguments: &[&str]) -> Result<Cli, clap::Error> {
    Cli::try_parse_from(normalize_legacy_args(
        arguments.iter().map(OsString::from),
    ))
}

#[test]
fn accepts_familiar_doom_spellings_and_preserves_file_order() {
    let cli = parse(&[
        "redlink",
        "-iwad",
        "doom2.wad",
        "-file",
        "first.wad",
        "second.wad",
        "-warp",
        "12",
        "-skill",
        "4",
    ])
    .unwrap();

    assert_eq!(cli.iwad, Some(PathBuf::from("doom2.wad")));
    assert_eq!(
        cli.file,
        [PathBuf::from("first.wad"), PathBuf::from("second.wad")]
    );
    assert_eq!(cli.warp, ["12"]);
    assert_eq!(cli.skill, Some(4));
}

#[test]
fn audio_disable_options_accept_modern_and_doom_spellings() {
    let cli =
        parse(&["redlink", "--no-sound", "-nosfx", "--no-music"]).unwrap();
    let request = LaunchRequest::from(cli);
    assert!(request.no_sound);
    assert!(request.no_sfx);
    assert!(request.no_music);

    let cli = parse(&["redlink", "-nosound", "--no-sfx", "-nomusic"]).unwrap();
    let request = LaunchRequest::from(cli);
    assert!(request.no_sound);
    assert!(request.no_sfx);
    assert!(request.no_music);
}

#[test]
fn only_a_launch_without_map_or_skill_opens_at_the_title_screen() {
    let request =
        |arguments: &[&str]| LaunchRequest::from(parse(arguments).unwrap());
    assert!(request(&["redlink", "-iwad", "doom.wad"]).starts_at_title());
    assert!(!request(&["redlink", "-warp", "1", "2"]).starts_at_title());
    assert!(!request(&["redlink", "-skill", "4"]).starts_at_title());
    #[cfg(feature = "devtools")]
    assert!(!request(&["redlink", "dev", "frame-stats"]).starts_at_title());
}

#[cfg(feature = "devtools")]
#[test]
fn developer_tools_run_only_under_dev() {
    use redlink_devtools::{DevCommand, SnapshotStep};
    let request =
        |arguments: &[&str]| LaunchRequest::from(parse(arguments).unwrap());
    assert_eq!(
        request(&["redlink", "dev", "actor-sim", "35"]).dev_command,
        Some(DevCommand::ActorSim {
            tics: 35,
            fire: false,
            god: false,
            at: None
        })
    );
    assert_eq!(
        request(&["redlink", "dev", "actor-sim", "35", "--fire"]).dev_command,
        Some(DevCommand::ActorSim {
            tics: 35,
            fire: true,
            god: false,
            at: None
        })
    );
    assert_eq!(
        request(&[
            "redlink",
            "dev",
            "world-sim",
            "7",
            "--forward",
            "0.5",
            "--strafe",
            "-1",
            "--turn",
            "12",
            "--use",
            "--fire",
            "--god",
            "--at",
            "-64,32"
        ])
        .dev_command,
        Some(DevCommand::WorldSim {
            tics: 7,
            forward: 0.5,
            strafe: -1.0,
            turn: 12.0,
            use_line: true,
            fire: true,
            god: true,
            at: Some("-64,32".parse().unwrap()),
        })
    );
    assert!(
        parse(&["redlink", "dev", "world-sim", "1", "--forward", "1.1"])
            .is_err()
    );
    assert_eq!(
        request(&["redlink", "dev", "actor-sim", "1", "--at", "-64,32"])
            .dev_command,
        Some(DevCommand::ActorSim {
            tics: 1,
            fire: false,
            god: false,
            at: Some("-64,32".parse().unwrap()),
        })
    );
    assert_eq!(
        request(&["redlink", "dev", "frame-stats", "--fire"]).dev_command,
        Some(DevCommand::FrameStats { turn: false, fire: true, god: false })
    );
    assert_eq!(
        request(&["redlink", "dev", "actor-sim", "9", "--god"]).dev_command,
        Some(DevCommand::ActorSim {
            tics: 9,
            fire: false,
            god: true,
            at: None
        })
    );
    assert_eq!(
        request(&["redlink", "dev", "frame-stats", "--god"]).dev_command,
        Some(DevCommand::FrameStats { turn: false, fire: false, god: true })
    );
    assert_eq!(request(&["redlink", "-iwad", "x.wad"]).dev_command, None);
    assert_eq!(
        request(&["redlink", "dev", "view-coverage", "--views", "8"])
            .dev_command,
        Some(DevCommand::ViewCoverage {
            views: 8,
            min_pixels: 10,
            size: "640x360".parse().unwrap(),
        })
    );
    assert_eq!(
        request(&["redlink", "dev", "specials", "--special", "252,253"])
            .dev_command,
        Some(DevCommand::Specials { numbers: vec![252, 253] })
    );
    assert!(
        parse(&["redlink", "dev", "view-coverage", "--views", "0"]).is_err()
    );
    assert!(parse(&["redlink", "actor-sim", "35"]).is_err());
    assert!(parse(&["redlink", "--inspect-gpu"]).is_err());
    assert!(parse(&["redlink", "dev"]).is_err());
    let snapshot = request(&[
        "redlink",
        "dev",
        "snapshot",
        "out.png",
        "--at",
        "-32,635",
        "--tics",
        "35",
        "--cross",
        "6007",
        "--tics",
        "70",
        "--use",
        "12",
        "--pitch",
        "-10",
        "--against",
        "reference.png",
    ]);
    let Some(DevCommand::Snapshot {
        output,
        against,
        at,
        pitch,
        size,
        fov,
        steps,
        ..
    }) = snapshot.dev_command
    else {
        panic!("expected a snapshot");
    };
    assert_eq!(output, PathBuf::from("out.png"));
    assert_eq!(against, Some(PathBuf::from("reference.png")));
    assert_eq!((at.x, at.y), (-32.0, 635.0));
    assert_eq!(
        steps.0,
        [
            SnapshotStep::Tics(35),
            SnapshotStep::Cross(6007),
            SnapshotStep::Tics(70),
            SnapshotStep::Use(12),
        ]
    );
    assert_eq!(
        (pitch, size.to_string(), fov),
        (-10.0, "1280x720".into(), 90.0)
    );
}

#[cfg(feature = "devtools")]
#[test]
fn game_options_and_dev_switches_work_before_and_after_dev() {
    let before = LaunchRequest::from(
        parse(&[
            "redlink",
            "-iwad",
            "doom2.wad",
            "-warp",
            "28",
            "--dev-free-flight",
            "dev",
            "map-geometry",
        ])
        .unwrap(),
    );
    let after = LaunchRequest::from(
        parse(&[
            "redlink",
            "dev",
            "map-geometry",
            "-iwad",
            "doom2.wad",
            "-warp",
            "28",
            "--dev-free-flight",
        ])
        .unwrap(),
    );
    for request in [before, after] {
        assert_eq!(request.iwad, Some(PathBuf::from("doom2.wad")));
        assert_eq!(request.warp, ["28"]);
        assert!(request.dev_switches.dev_free_flight);
        assert!(request.dev_command.is_some());
    }
    assert!(parse(&["redlink", "--noclip"]).is_err());
}

#[cfg(feature = "devtools")]
#[test]
fn free_flight_leaves_the_world_running_unless_it_is_frozen() {
    let switches =
        |args: &[&str]| LaunchRequest::from(parse(args).unwrap()).dev_switches;
    assert!(!switches(&["redlink", "--dev-free-flight"]).dev_freeze);
    assert!(switches(&["redlink", "--dev-freeze"]).dev_freeze);
    assert!(!switches(&["redlink", "--dev-freeze"]).dev_free_flight);
}

#[cfg(not(feature = "devtools"))]
#[test]
fn a_build_without_developer_tools_has_no_dev_command_or_switches() {
    assert!(parse(&["redlink", "dev", "gpu"]).is_err());
    assert!(parse(&["redlink", "--dev-free-flight"]).is_err());
    let request = LaunchRequest::from(parse(&["redlink"]).unwrap());
    assert!(!request.dev_switches.dev_free_flight);
}

#[test]
fn warp_passes_each_monster_modifier_to_level_loading() {
    for (flag, fast, respawn) in
        [("--fast", true, false), ("-respawn", false, true)]
    {
        let cli = parse(&["redlink", "--warp", "E1M1", "--skill", "2", flag])
            .unwrap();
        let request = LaunchRequest::from(cli);
        assert_eq!(
            request.level_options(),
            redlink_engine::LevelOptions {
                skill: redlink_engine::SkillLevel::Easy,
                no_monsters: false,
                fast,
                respawn,
            }
        );
    }
}

#[test]
fn rejects_skill_outside_the_classic_range() {
    let error = parse(&["redlink", "--skill", "6"]).unwrap_err();
    assert_eq!(error.kind(), clap::error::ErrorKind::ValueValidation);
}

#[test]
fn renderer_option_selects_a_supported_native_backend() {
    let cli = parse(&["redlink", "--renderer", "vulkan"]).unwrap();
    assert_eq!(cli.renderer, Some(cli::RendererChoice::Vulkan));

    let cli = parse(&["redlink", "--renderer", "auto"]).unwrap();
    assert_eq!(
        cli.renderer.map(cli::RendererChoice::selection),
        Some(redlink_render::RendererSelection::Auto),
    );

    assert!(parse(&["redlink", "--renderer", "software"]).is_err());
}

#[test]
fn new_game_menu_selects_a_skill_and_escape_returns_to_main_menu() {
    let mut menu = MenuController::new(
        GameDefinitions::builtin(),
        &ScreenPictures::default(),
        vec![1, 2, 3],
        MapNamingScheme::Episodes,
        320.0,
    );
    menu.open(MenuKind::Doom);
    assert_eq!(menu.key(KeyCode::Enter), None);
    assert_eq!(menu.key(KeyCode::ArrowDown), None);
    assert_eq!(menu.key(KeyCode::Enter), None);
    assert_eq!(menu.key(KeyCode::ArrowDown), None);
    assert_eq!(
        menu.key(KeyCode::Enter),
        Some(MenuAction::NewGame {
            map: LumpName::parse("E2M1").unwrap(),
            skill: redlink_engine::SkillLevel::Hard,
        }),
    );
    menu.close();
    menu.open(MenuKind::Doom);
    assert_eq!(menu.key(KeyCode::Escape), Some(MenuAction::Resume));
    assert_eq!(menu.active(), Some(MenuKind::Doom));
}

#[test]
fn nightmare_requires_confirmation_and_can_be_cancelled() {
    let mut menu = MenuController::new(
        GameDefinitions::builtin(),
        &ScreenPictures::default(),
        vec![1],
        MapNamingScheme::Episodes,
        320.0,
    );
    menu.open(MenuKind::Doom);
    assert_eq!(menu.key(KeyCode::Enter), None);
    assert_eq!(menu.key(KeyCode::Enter), None);
    assert_eq!(menu.key(KeyCode::ArrowDown), None);
    assert_eq!(menu.key(KeyCode::ArrowDown), None);
    assert_eq!(menu.key(KeyCode::Enter), None);
    assert_eq!(menu.key(KeyCode::KeyN), None);
    assert_eq!(menu.key(KeyCode::Enter), None);
    assert_eq!(
        menu.key(KeyCode::KeyY),
        Some(MenuAction::NewGame {
            map: LumpName::parse("E1M1").unwrap(),
            skill: redlink_engine::SkillLevel::Nightmare,
        })
    );
}

#[test]
fn episode_hotkeys_match_doom_and_unavailable_shareware_episodes_are_blocked() {
    let mut menu = MenuController::new(
        GameDefinitions::builtin(),
        &ScreenPictures::default(),
        vec![1],
        MapNamingScheme::Episodes,
        320.0,
    );
    menu.open(MenuKind::Doom);
    assert_eq!(menu.key(KeyCode::Enter), None);
    assert_eq!(menu.key(KeyCode::KeyT), None);
    assert_eq!(menu.key(KeyCode::Space), None);
    assert_eq!(menu.key(KeyCode::KeyK), None);
    assert_eq!(
        menu.key(KeyCode::Enter),
        Some(MenuAction::NewGame {
            map: LumpName::parse("E1M1").unwrap(),
            skill: redlink_engine::SkillLevel::Medium,
        }),
    );
}

#[test]
fn new_game_and_skill_hotkeys_match_the_original_menu() {
    let mut menu = MenuController::new(
        GameDefinitions::builtin(),
        &ScreenPictures::default(),
        vec![1],
        MapNamingScheme::Episodes,
        320.0,
    );
    menu.open(MenuKind::Doom);
    assert_eq!(menu.key(KeyCode::KeyN), None);
    assert_eq!(menu.key(KeyCode::KeyK), None);
    assert_eq!(
        menu.key(KeyCode::KeyU),
        Some(MenuAction::NewGame {
            map: LumpName::parse("E1M1").unwrap(),
            skill: redlink_engine::SkillLevel::Hard,
        }),
    );
}

#[test]
fn the_menu_lists_episode_four_only_when_it_is_there() {
    for (available, down_presses, chosen) in [
        (vec![1], 3, 1),
        (vec![1, 2, 3], 3, 1),
        (vec![1, 2, 3, 4], 3, 4),
        (vec![1, 2, 3, 4], 4, 1),
    ] {
        let mut menu = MenuController::new(
            GameDefinitions::builtin(),
            &ScreenPictures::default(),
            available,
            MapNamingScheme::Episodes,
            320.0,
        );
        menu.open(MenuKind::Doom);
        assert_eq!(menu.key(KeyCode::Enter), None);
        for _ in 0..down_presses {
            assert_eq!(menu.key(KeyCode::ArrowDown), None);
        }
        assert_eq!(menu.key(KeyCode::Enter), None);
        assert_eq!(
            menu.key(KeyCode::Enter),
            Some(MenuAction::NewGame {
                map: LumpName::parse(&format!("E{chosen}M1")).unwrap(),
                skill: redlink_engine::SkillLevel::Medium,
            }),
        );
    }
}

#[test]
fn quit_asks_first_and_ignores_keys_that_do_not_answer() {
    let mut menu = MenuController::new(
        GameDefinitions::builtin(),
        &ScreenPictures::default(),
        vec![1],
        MapNamingScheme::Numbered,
        320.0,
    );
    menu.open(MenuKind::Doom);
    assert_eq!(menu.key(KeyCode::KeyQ), None);
    assert_eq!(menu.key(KeyCode::Enter), None);
    assert_eq!(menu.key(KeyCode::KeyN), None);
    assert_eq!(menu.key(KeyCode::Enter), None);
    assert_eq!(menu.key(KeyCode::KeyY), Some(MenuAction::Quit));
}

#[test]
fn f10_asks_to_quit_and_no_returns_to_the_game() {
    let mut menu = MenuController::new(
        GameDefinitions::builtin(),
        &ScreenPictures::default(),
        vec![1],
        MapNamingScheme::Numbered,
        320.0,
    );
    menu.open_shortcut(MenuShortcut::Quit);
    assert_eq!(menu.active(), Some(MenuKind::Doom));
    assert_eq!(menu.key(KeyCode::KeyN), Some(MenuAction::Resume));
    menu.close();
    menu.open_shortcut(MenuShortcut::Quit);
    assert_eq!(menu.key(KeyCode::KeyY), Some(MenuAction::Quit));
    menu.open(MenuKind::Doom);
    assert_eq!(menu.key(KeyCode::KeyQ), None);
    assert_eq!(menu.key(KeyCode::KeyN), None);
    assert_eq!(menu.active(), Some(MenuKind::Doom));
}

#[test]
fn options_can_be_exited_back_to_the_main_menu_and_game() {
    let mut menu = MenuController::new(
        GameDefinitions::builtin(),
        &ScreenPictures::default(),
        vec![1],
        MapNamingScheme::Episodes,
        320.0,
    );
    menu.open(MenuKind::Doom);
    menu.key(KeyCode::KeyO);
    assert_eq!(menu.key(KeyCode::Enter), None);
    assert_eq!(menu.key(KeyCode::Escape), None);
    assert_eq!(menu.key(KeyCode::Escape), None);
    menu.set_in_game(true);
    assert_eq!(menu.key(KeyCode::Escape), Some(MenuAction::Resume));
}

#[test]
fn f7_asks_to_end_the_game_and_no_returns_to_it() {
    let mut menu = MenuController::new(
        GameDefinitions::builtin(),
        &ScreenPictures::default(),
        vec![1],
        MapNamingScheme::Episodes,
        320.0,
    );
    menu.open_shortcut(MenuShortcut::EndGame);
    assert_eq!(menu.active(), None);
    menu.set_in_game(true);
    menu.open_shortcut(MenuShortcut::EndGame);
    assert_eq!(menu.key(KeyCode::KeyN), Some(MenuAction::Resume));
    menu.close();
    menu.open_shortcut(MenuShortcut::EndGame);
    assert_eq!(menu.key(KeyCode::KeyY), Some(MenuAction::EndGame));
}

#[test]
fn a_save_question_does_what_y_asks_for_and_otherwise_returns_to_the_game() {
    let mut menu = MenuController::new(
        GameDefinitions::builtin(),
        &ScreenPictures::default(),
        vec![1],
        MapNamingScheme::Episodes,
        320.0,
    );
    let mut answer = |page, key| {
        menu.open(MenuKind::Doom);
        menu.show_save_message(page, "message");
        menu.key(key)
    };
    let (save, load) = (SaveMessage::Quicksave, SaveMessage::Quickload);
    assert_eq!(answer(save, KeyCode::KeyY), Some(MenuAction::Quicksave));
    assert_eq!(answer(load, KeyCode::KeyY), Some(MenuAction::Quickload));
    for page in [save, load] {
        for key in [KeyCode::KeyN, KeyCode::Space, KeyCode::Escape] {
            assert_eq!(answer(page, key), Some(MenuAction::Resume));
        }
        assert_eq!(answer(page, KeyCode::KeyX), None);
    }
    for key in [KeyCode::KeyY, KeyCode::KeyX, KeyCode::Escape] {
        assert_eq!(answer(SaveMessage::Notice, key), Some(MenuAction::Resume));
    }
}

#[test]
fn f5_toggles_the_detail_level() {
    let mut menu = MenuController::new(
        GameDefinitions::builtin(),
        &ScreenPictures::default(),
        vec![1],
        MapNamingScheme::Numbered,
        320.0,
    );
    assert!(!menu.toggle_detail());
    assert!(menu.toggle_detail());
}

#[test]
fn rejects_unknown_legacy_options() {
    let error = parse(&["redlink", "-unknown"]).unwrap_err();
    assert_eq!(error.kind(), clap::error::ErrorKind::UnknownArgument);
}

#[test]
fn warp_names_support_classic_and_commercial_spellings() {
    let resources = ResourceStore::new();
    assert_eq!(
        select_map_name(&resources, &["2".into(), "3".into()])
            .unwrap()
            .as_str(),
        "E2M3"
    );
    assert_eq!(
        select_map_name(&resources, &["7".into()]).unwrap().as_str(),
        "MAP07"
    );
    assert_eq!(
        select_map_name(&resources, &["map12".into()]).unwrap().as_str(),
        "MAP12"
    );
}

#[test]
fn input_state_translates_held_keys_and_consumes_mouse_delta() {
    let mut input = WindowInput::default();
    input.set_key(KeyCode::KeyW, true);
    input.set_key(KeyCode::KeyA, true);
    input.gameplay.add_look_delta(1.0, -2.0);
    input.gameplay.add_look_delta(3.0, -6.0);
    let camera = input.gameplay.take_camera_input();
    assert_eq!(camera.forward, 1.0);
    assert_eq!(camera.strafe, -1.0);
    assert_eq!(camera.yaw, -0.01);
    assert_eq!(camera.pitch, 0.02);
    input.set_key(KeyCode::KeyS, true);
    let next = input.gameplay.take_camera_input();
    assert_eq!(next, CameraInput { strafe: -1.0, ..CameraInput::default() });
}

#[test]
fn use_keys_request_one_use_per_press() {
    let mut input = WindowInput::default();
    assert!(!input.gameplay.take_use_request());
    input.set_key(KeyCode::KeyE, true);
    assert!(input.gameplay.take_use_request());
    // Holding the key does not repeat the use.
    assert!(!input.gameplay.take_use_request());
    input.set_key(KeyCode::KeyE, false);
    input.set_key(KeyCode::Space, true);
    assert!(input.gameplay.take_use_request());
    assert_eq!(input.gameplay.take_camera_input().vertical, 1.0);
    input.set_key(KeyCode::Space, false);
    assert_eq!(input.gameplay.take_camera_input().vertical, 0.0);
}

#[test]
fn the_left_mouse_button_attacks_only_while_the_mouse_is_captured() {
    let mut input = WindowInput::default();
    input.set_mouse_button(MouseButton::Left, true, true);
    assert!(!input.gameplay.attack_held());
    assert!(!input.gameplay.take_attack_request());

    input.mouse_captured = true;
    input.set_mouse_button(MouseButton::Right, true, true);
    assert!(!input.gameplay.attack_held());
    input.set_mouse_button(MouseButton::Left, true, true);
    assert!(input.gameplay.attack_held());
    assert!(input.gameplay.take_attack_request());

    input.mouse_captured = false;
    input.set_mouse_button(MouseButton::Left, false, true);
    assert!(!input.gameplay.attack_held());
}

#[test]
fn only_mouse_buttons_count_for_a_double_click() {
    let mut input = WindowInput::default();
    input.mouse_captured = true;
    input.bindings.rebind_mouse_button(Action::Forward, MouseButton::Right);
    input.set_key(KeyCode::KeyW, true);
    let held = input.gameplay.held_movement();
    assert!(held.forward && !held.mouse_forward && !held.mouse_strafe);

    input.set_mouse_button(MouseButton::Right, true, true);
    let held = input.gameplay.held_movement();
    assert!(held.mouse_forward && !held.mouse_strafe);

    input.set_mouse_button(MouseButton::Right, false, true);
    let held = input.gameplay.held_movement();
    assert!(held.forward && !held.mouse_forward);
}

#[test]
fn noclip_key_requests_one_toggle_per_press() {
    let mut input = WindowInput::default();
    assert!(!input.gameplay.take_noclip_toggle());

    input.set_key(KeyCode::KeyN, true);
    assert!(input.gameplay.take_noclip_toggle());
    assert!(!input.gameplay.take_noclip_toggle());

    input.set_key(KeyCode::KeyN, false);
    assert!(!input.gameplay.take_noclip_toggle());
    input.set_key(KeyCode::KeyN, true);
    assert!(input.gameplay.take_noclip_toggle());
}

#[test]
fn focus_loss_drops_held_input_and_resumes_only_a_dropped_capture() {
    let mut input = WindowInput::default();
    input.set_key(KeyCode::KeyW, true);
    input.gameplay.add_look_delta(4.0, 0.0);
    input.mouse_captured = true;
    input.set_key(KeyCode::KeyE, true);
    input.set_key(KeyCode::KeyN, true);

    input.focus_lost();
    assert!(!input.gameplay.take_use_request());
    assert!(!input.gameplay.take_noclip_toggle());
    assert_eq!(input.gameplay.take_camera_input(), CameraInput::default());
    // A second loss before focus returns must not forget the capture.
    input.mouse_captured = false;
    input.focus_lost();
    assert!(input.focus_gained());
    assert!(!input.focus_gained(), "capture resumes once per focus loss");

    // The mouse was released on purpose before focus was lost.
    let mut released = WindowInput::default();
    released.focus_lost();
    assert!(!released.focus_gained());
}

#[test]
fn noclip_controller_moves_and_clamps_pitch() {
    let camera = Camera { position: Vec3::ZERO, forward: Vec3::X };
    let mut controller = NoclipController::new(camera, 100.0);
    controller.update(
        CameraInput {
            forward: 1.0,
            yaw: 90.0_f32.to_radians(),
            pitch: 180.0_f32.to_radians(),
            ..CameraInput::default()
        },
        0.5,
    );
    let camera = controller.camera();
    assert!(camera.position.abs_diff_eq(Vec3::new(0.0, 0.0, -50.0), 0.001));
    assert!(camera.forward.y < 1.0);
    assert!(camera.forward.y > 0.99);
}

#[test]
fn developer_camera_keeps_its_pose_separate_from_player_view() {
    let player = Camera { position: Vec3::ZERO, forward: Vec3::X };
    let mut views = CameraViews::new(player, true);
    let developer = views.update(
        player,
        CameraInput { forward: 1.0, ..CameraInput::default() },
        1.0,
    );
    assert_ne!(developer.position, player.position);

    views.toggle();
    assert_eq!(views.update(player, CameraInput::default(), 0.0), player);
    views.toggle();
    assert_eq!(views.update(player, CameraInput::default(), 0.0), developer);
}

#[test]
fn the_view_stays_level_without_mouselook() {
    use crate::controls::next_pitch;

    assert_eq!(next_pitch(0.25, 0.5, true), 0.75);
    assert_eq!(next_pitch(1.0, 9.0, true), 89.0_f32.to_radians());
    assert_eq!(next_pitch(0.25, 0.5, false), 0.0);
}

#[test]
fn inverting_the_mouse_only_flips_vertical_motion() {
    use crate::settings::Settings;

    let mut settings = Settings { mouse_sensitivity: 9, ..Settings::default() };
    let [x, y] = settings.look_delta(10.0, -20.0);
    assert!((x - 14.0).abs() < 1e-4 && (y + 28.0).abs() < 1e-4);
    settings.invert_mouse = true;
    assert_eq!(settings.look_delta(10.0, -20.0), [x, -y]);
}

#[test]
fn always_run_inverts_the_run_key() {
    let walking = HeldMovement::default();
    let running = HeldMovement { run: true, ..HeldMovement::default() };
    assert!(!tic_input(walking, false).run);
    assert!(tic_input(running, false).run);
    assert!(tic_input(walking, true).run);
    assert!(!tic_input(running, true).run);
}
