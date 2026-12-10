use super::weapon_position;

#[test]
fn a_raised_weapon_sits_where_classic_doom_draws_it_above_the_status_bar() {
    assert_eq!(weapon_position(320.0, 168.0, [0.0, 32.0]), [1.0, 16.0]);
}

#[test]
fn a_full_screen_view_draws_the_weapon_lower_by_its_larger_middle() {
    assert_eq!(weapon_position(320.0, 200.0, [0.0, 32.0]), [1.0, 32.0]);
}

#[test]
fn wide_screens_center_the_weapon() {
    assert_eq!(weapon_position(426.0, 168.0, [0.0, 128.0]), [54.0, 112.0]);
}
