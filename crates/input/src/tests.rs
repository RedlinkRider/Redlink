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
