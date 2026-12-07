use super::*;

#[test]
fn a_requested_yaw_turns_the_next_update_by_that_angle() {
    let mut input = InputState::default();
    input.add_yaw(std::f32::consts::FRAC_PI_4);

    let turn = input.take_camera_input().yaw;
    assert!((turn - std::f32::consts::FRAC_PI_4).abs() < 1e-6);
    assert_eq!(input.take_camera_input().yaw, 0.0);
}
