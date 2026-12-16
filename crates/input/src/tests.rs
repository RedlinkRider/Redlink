use super::*;

#[test]
fn a_requested_yaw_turns_the_next_update_by_that_angle() {
    let mut input = InputState::default();
    input.add_yaw(std::f32::consts::FRAC_PI_4);

    let turn = input.take_camera_input().yaw;
    assert!((turn - std::f32::consts::FRAC_PI_4).abs() < 1e-6);
    assert_eq!(input.take_camera_input().yaw, 0.0);
}

#[test]
fn attack_is_held_until_released_and_requested_once_per_press() {
    let mut input = InputState::default();
    input.set_action(Action::Attack, true);
    assert!(input.attack_held());
    assert!(input.take_attack_request());
    assert!(!input.take_attack_request());
    assert!(input.attack_held());
    input.set_action(Action::Attack, false);
    assert!(!input.attack_held());
}

#[test]
fn the_last_weapon_slot_pressed_is_taken_once() {
    let mut input = InputState::default();
    input.set_action(Action::WeaponSlot(3), true);
    input.set_action(Action::WeaponSlot(4), true);
    input.set_action(Action::WeaponSlot(4), false);
    assert_eq!(input.take_weapon_slot(), Some(4));
    assert_eq!(input.take_weapon_slot(), None);
}

#[test]
fn held_movement_follows_presses_and_releases() {
    let mut input = InputState::default();
    input.set_action(Action::Run, true);
    input.set_action(Action::TurnLeft, true);
    input.set_action(Action::Forward, true);
    input.set_action(Action::Forward, false);
    let held = input.held_movement();
    assert!(held.run && held.turn_left && !held.forward && !held.strafe);
}

#[test]
fn discarding_requests_keeps_held_keys_weapon_slot_and_noclip() {
    let mut input = InputState::default();
    for action in [
        Action::Use,
        Action::Attack,
        Action::Forward,
        Action::WeaponSlot(3),
        Action::ToggleNoclip,
    ] {
        input.set_action(action, true);
    }
    input.add_look_delta(4.0, 2.0);

    input.discard_requests();

    assert!(!input.take_use_request());
    assert!(!input.take_attack_request());
    let camera = input.take_camera_input();
    assert_eq!(camera, CameraInput { forward: 1.0, ..CameraInput::default() });
    assert!(input.attack_held());
    assert_eq!(input.take_weapon_slot(), Some(3));
    assert!(input.take_noclip_toggle());
}

#[test]
fn mouse_strafe_preserves_pitch_and_requested_turns() {
    let mut input = InputState::default();
    input.set_action(Action::Strafe, true);
    input.add_yaw(0.5);
    input.add_look_delta(-7.0, 3.0);
    let player = input.take_player_input(false);
    assert_eq!(player.mouse_strafe, -7.0);
    assert_eq!(player.yaw, 0.5);
    assert!(player.pitch < 0.0);
    assert_eq!(input.take_player_input(false), CameraInput::default());
    input.add_look_delta(-7.0, 3.0);
    let camera = input.take_camera_input();
    assert!(camera.yaw > 0.0);
    assert_eq!(camera.mouse_strafe, 0.0);
    input.set_action(Action::Strafe, false);
    input.add_look_delta(-7.0, 3.0);
    assert_eq!(input.take_player_input(false), camera);
}

#[test]
fn lookstrafe_redirects_mouse_motion_without_the_strafe_key() {
    let mut input = InputState::default();
    input.add_look_delta(8.0, 3.0);
    let player = input.take_player_input(true);
    assert_eq!(player.mouse_strafe, 8.0);
    assert_eq!(player.yaw, 0.0);
    assert!(player.pitch < 0.0);
    assert!(!input.held_movement().strafe);
}
