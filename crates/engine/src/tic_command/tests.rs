use super::{DoubleClick, TicCommand, TicCommandBuilder, TicInput};

fn built(input: TicInput) -> TicCommand {
    TicCommandBuilder::default().build(input)
}

#[test]
fn walking_and_running_move_forward_by_the_classic_amounts() {
    let walk = TicInput { forward: true, ..TicInput::default() };
    assert_eq!(built(walk).forward_move, 25);
    assert_eq!(built(TicInput { run: true, ..walk }).forward_move, 50);
    assert_eq!(
        built(TicInput { forward: false, backward: true, ..walk }).forward_move,
        -25
    );
}

#[test]
fn strafing_moves_sideways_and_opposite_keys_cancel() {
    let right = TicInput { strafe_right: true, ..TicInput::default() };
    assert_eq!(built(right).side_move, 24);
    assert_eq!(built(TicInput { run: true, ..right }).side_move, 40);
    assert_eq!(built(TicInput { strafe_left: true, ..right }).side_move, 0);
}

#[test]
fn a_turn_key_turns_slowly_for_six_tics_then_at_full_speed() {
    let mut builder = TicCommandBuilder::default();
    let left = TicInput { turn_left: true, ..TicInput::default() };
    let turns: Vec<_> = (0..8).map(|_| builder.build(left).turn).collect();
    assert_eq!(turns, [320, 320, 320, 320, 320, 640, 640, 640]);
    let right = TicInput { turn_right: true, run: true, ..TicInput::default() };
    assert_eq!(builder.build(right).turn, -1280);
    builder.build(TicInput::default());
    assert_eq!(builder.build(left).turn, 320);
}

#[test]
fn the_strafe_key_turns_the_turn_keys_into_side_moves() {
    let input =
        TicInput { turn_right: true, strafe: true, ..TicInput::default() };
    let command = built(input);
    assert_eq!((command.turn, command.side_move), (0, 24));
}

#[test]
fn buttons_pass_through() {
    let command = built(TicInput {
        attack: true,
        use_action: true,
        ..TicInput::default()
    });
    assert!(command.attack && command.use_action);
}

#[test]
fn prolonged_turns_keep_full_speed() {
    let mut builder =
        TicCommandBuilder { turn_held_tics: super::SLOW_TURN_TICS };
    let left = TicInput { turn_left: true, ..TicInput::default() };
    assert_eq!(builder.build(left).turn, 640);
    assert_eq!(builder.turn_held_tics, super::SLOW_TURN_TICS);
}

/// The tics, counted from 0, on which a double click completes for a button
/// held during `presses`, after two idle tics.
fn double_clicks(presses: &[std::ops::Range<u32>]) -> Vec<u32> {
    let mut clicks = DoubleClick::default();
    clicks.tic(false);
    clicks.tic(false);
    (0..100)
        .filter(|tic| clicks.tic(presses.iter().any(|on| on.contains(tic))))
        .collect()
}

#[test]
fn two_quick_clicks_are_a_double_click_on_the_second_press() {
    assert_eq!(double_clicks(&[0..4, 8..12]), [8]);
    assert_eq!(double_clicks(&[0..4, 8..12, 16..20, 24..28]), [8, 24]);
}

#[test]
fn more_than_twenty_idle_tics_between_clicks_are_no_double_click() {
    assert_eq!(double_clicks(&[0..4, 25..29]), [25]);
    assert_eq!(double_clicks(&[0..4, 26..30]), [0_u32; 0]);
}

#[test]
fn one_press_and_a_held_button_are_no_double_click() {
    assert_eq!(double_clicks(&[0..2, 2..4]), [0_u32; 0]);
    assert_eq!(double_clicks(&[0..50, 50..100]), [0_u32; 0]);
}

#[test]
fn one_press_after_a_long_hold_is_a_double_click() {
    assert_eq!(double_clicks(&[0..30, 34..38]), [34]);
}

#[test]
fn cleared_clicks_need_two_more() {
    let mut clicks = DoubleClick::default();
    for held in [false, false, true, true, true] {
        assert!(!clicks.tic(held));
    }
    clicks.clear();
    for held in [false, false, false, true, true, true, false, false, false] {
        assert!(!clicks.tic(held));
    }
    assert!(clicks.tic(true));
}
