use std::ffi::OsString;
use std::path::PathBuf;

use super::controls::{
    Camera, CameraViews, NoclipController, player_view_pose, tic_input,
};
use super::startup::select_map_name;
use super::*;
use crate::menu::{MenuAction, MenuController, MenuKind, MenuShortcut};
use crate::screen::ScreenPictures;
use crate::window::input::WindowInput;
use glam::Vec3;
use redlink_definitions::MapNamingScheme;
use redlink_input::{CameraInput, HeldMovement};
use redlink_render::AdapterReport;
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
fn only_a_launch_without_map_or_skill_opens_at_the_title_screen() {
    let request =
        |arguments: &[&str]| LaunchRequest::from(parse(arguments).unwrap());
    assert!(request(&["redlink", "-iwad", "doom.wad"]).starts_at_title());
    assert!(!request(&["redlink", "-warp", "1", "2"]).starts_at_title());
    assert!(!request(&["redlink", "-skill", "4"]).starts_at_title());
    assert!(!request(&["redlink", "--frame-stats"]).starts_at_title());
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
            episode: Some(2),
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
            episode: Some(1),
            skill: redlink_engine::SkillLevel::Nightmare,
        })
    );
}

#[test]
fn episode_hotkeys_match_doom_and_unavailable_shareware_episodes_are_blocked() {
    let mut menu = MenuController::new(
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
            episode: Some(1),
            skill: redlink_engine::SkillLevel::Medium,
        }),
    );
}

#[test]
fn new_game_and_skill_hotkeys_match_the_original_menu() {
    let mut menu = MenuController::new(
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
            episode: Some(1),
            skill: redlink_engine::SkillLevel::Hard,
        }),
    );
}

#[test]
fn registered_episode_four_uses_episode_one_like_doom_110() {
    let mut menu = MenuController::new(
        &ScreenPictures::default(),
        vec![1, 2, 3],
        MapNamingScheme::Episodes,
        320.0,
    );
    menu.open(MenuKind::Doom);
    assert_eq!(menu.key(KeyCode::Enter), None);
    for _ in 0..3 {
        assert_eq!(menu.key(KeyCode::ArrowDown), None);
    }
    assert_eq!(menu.key(KeyCode::Enter), None);
    assert_eq!(
        menu.key(KeyCode::Enter),
        Some(MenuAction::NewGame {
            episode: Some(1),
            skill: redlink_engine::SkillLevel::Medium,
        }),
    );
}

#[test]
fn quit_asks_first_and_ignores_keys_that_do_not_answer() {
    let mut menu = MenuController::new(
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
fn end_game_asks_first_and_only_during_a_game() {
    let mut menu = MenuController::new(
        &ScreenPictures::default(),
        vec![1],
        MapNamingScheme::Episodes,
        320.0,
    );
    menu.open(MenuKind::Doom);
    menu.key(KeyCode::KeyO);
    assert_eq!(menu.key(KeyCode::Enter), None);
    assert_eq!(menu.key(KeyCode::KeyY), None);
    menu.set_in_game(true);
    assert_eq!(menu.key(KeyCode::Enter), None);
    assert_eq!(menu.key(KeyCode::KeyN), None);
    assert_eq!(menu.key(KeyCode::Enter), None);
    assert_eq!(menu.key(KeyCode::KeyY), Some(MenuAction::EndGame));
}

#[test]
fn f7_asks_to_end_the_game_and_no_returns_to_it() {
    let mut menu = MenuController::new(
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
fn f5_toggles_the_detail_level() {
    let mut menu = MenuController::new(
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
fn inspection_requires_an_iwad() {
    let error = parse(&["redlink", "--inspect-iwad"]).unwrap_err();
    assert_eq!(error.kind(), clap::error::ErrorKind::MissingRequiredArgument);
}

#[test]
fn actor_simulation_takes_a_tic_count_and_requires_an_iwad() {
    let request =
        parse(&["redlink", "--iwad", "doom.wad", "--inspect-actor-sim", "35"])
            .unwrap();
    assert_eq!(request.inspect_actor_sim, Some(35));
    let error = parse(&["redlink", "--inspect-actor-sim", "35"]).unwrap_err();
    assert_eq!(error.kind(), clap::error::ErrorKind::MissingRequiredArgument);
}

#[test]
fn inspection_rejects_unrelated_launch_options() {
    let error = parse(&[
        "redlink",
        "--iwad",
        "doom2.wad",
        "--inspect-iwad",
        "--file",
        "mod.wad",
    ])
    .unwrap_err();
    assert_eq!(error.kind(), clap::error::ErrorKind::ArgumentConflict);
}

#[test]
fn resource_report_contains_mounted_iwad_entries() {
    let mut bytes = b"IWAD".to_vec();
    bytes.extend_from_slice(&1_i32.to_le_bytes());
    bytes.extend_from_slice(&15_i32.to_le_bytes());
    bytes.extend_from_slice(b"abc");
    bytes.extend_from_slice(&12_i32.to_le_bytes());
    bytes.extend_from_slice(&3_i32.to_le_bytes());
    bytes.extend_from_slice(b"PLAYPAL\0");

    let mut resources = ResourceStore::new();
    let mount = resources.mount_wad_bytes("memory.wad", bytes).unwrap();
    let mut output = Vec::new();
    write_resource_report(&resources, mount, &mut output).unwrap();
    let report = String::from_utf8(output).unwrap();

    assert!(report.contains("kind\tIwad"));
    assert!(report.contains("profile\tunknown"));
    assert!(report.contains("entries\t1"));
    assert!(report.contains("0\tGlobal\t\"PLAYPAL\"\t\"PLAYPAL\"\t3"));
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
fn noclip_is_an_explicit_developer_option() {
    let cli = parse(&["redlink", "--noclip"]).unwrap();
    assert!(cli.noclip);
}

#[test]
fn player_view_pose_uses_the_body_eye_height_for_raised_floors() {
    let (position, forward) =
        player_view_pose(12.0, -34.0, 65.0, 0.0, 0.0).expect("renderable pose");
    assert_eq!(position, [12.0, 65.0, 34.0]);
    assert_eq!(forward, [1.0, 0.0, 0.0]);
}

#[test]
fn player_view_pose_rejects_non_renderable_f64_coordinates() {
    assert!(player_view_pose(f64::INFINITY, 0.0, 41.0, 0.0, 0.0).is_none());
    assert!(
        player_view_pose(f64::from(f32::MAX) * 2.0, 0.0, 41.0, 0.0, 0.0)
            .is_none()
    );
}

fn adapter(name: &str) -> AdapterReport {
    AdapterReport {
        name: name.to_owned(),
        backend: "vulkan".to_owned(),
        device_type: "discrete GPU".to_owned(),
        driver: String::new(),
        driver_info: "1.2".to_owned(),
        vendor_id: 0x10de,
        device_id: 0x2684,
    }
}

#[test]
fn gpu_report_lists_adapters_and_the_automatic_choice() {
    let probe = AdapterProbe {
        adapters: vec![adapter("First"), adapter("Second")],
        selected: Some(1),
    };
    let mut output = Vec::new();
    write_gpu_report(&probe, Some("vulkan"), &mut output).unwrap();
    let report = String::from_utf8(output).unwrap();
    assert!(report.starts_with("Graphics adapters (WGPU_BACKEND=vulkan):\n"));
    assert!(report.contains(
        "  [0] First (discrete GPU) via vulkan; driver unknown 1.2; \
         vendor 0x10de, device 0x2684\n"
    ));
    assert!(report.contains("Automatic selection: [1]\n"));
}

#[test]
fn gpu_report_states_when_nothing_is_usable() {
    let mut output = Vec::new();
    write_gpu_report(&AdapterProbe::default(), None, &mut output).unwrap();
    let report = String::from_utf8(output).unwrap();
    assert!(report.contains("WGPU_BACKEND=unset"));
    assert!(report.contains("  none found\n"));
    assert!(report.contains("Automatic selection: no usable adapter\n"));
}

#[test]
fn gpu_inspection_needs_no_iwad_and_excludes_other_inspections() {
    assert!(parse(&["redlink", "--inspect-gpu"]).unwrap().inspect_gpu);
    assert!(
        parse(&["redlink", "--inspect-gpu", "--inspect-iwad", "--iwad", "x"])
            .is_err()
    );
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
fn always_run_inverts_the_run_key() {
    let walking = HeldMovement::default();
    let running = HeldMovement { run: true, ..HeldMovement::default() };
    assert!(!tic_input(walking, false).run);
    assert!(tic_input(running, false).run);
    assert!(tic_input(walking, true).run);
    assert!(!tic_input(running, true).run);
}
