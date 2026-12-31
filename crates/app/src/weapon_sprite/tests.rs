use super::{weapon_colormap_row, weapon_position};

#[test]
fn a_raised_weapon_sits_where_classic_doom_draws_it_above_the_status_bar() {
    assert_eq!(
        weapon_position(320.0, 10, 168.0, [0.0, 32.0]),
        ([1.0, 16.0], 1.0)
    );
}

#[test]
fn a_full_screen_view_draws_the_weapon_lower_by_its_larger_middle() {
    assert_eq!(
        weapon_position(320.0, 11, 200.0, [0.0, 32.0]),
        ([1.0, 32.0], 1.0)
    );
}

#[test]
fn a_higher_status_bar_lifts_the_weapon_by_half_of_it() {
    let (place, _) = weapon_position(320.0, 10, 150.0, [0.0, 32.0]);
    assert_eq!(place, [1.0, 7.0]);
}

#[test]
fn wide_screens_center_the_weapon() {
    assert_eq!(
        weapon_position(426.0, 10, 168.0, [0.0, 128.0]),
        ([54.0, 112.0], 1.0)
    );
}

#[test]
fn a_reduced_view_scales_the_weapon_about_its_middle() {
    // Half the view: the middle stays at (160, 84) and offsets halve.
    assert_eq!(
        weapon_position(320.0, 5, 168.0, [0.0, 32.0]),
        ([160.0 - 159.0 * 0.5, 84.0 - 68.0 * 0.5], 0.5)
    );
}

#[test]
fn the_weapon_takes_the_brightest_row_of_its_light_and_the_flash() {
    assert_eq!(weapon_colormap_row(false, 255, 0), 0);
    assert_eq!(weapon_colormap_row(false, 160, 0), 0);
    assert_eq!(weapon_colormap_row(false, 128, 0), 5);
    assert_eq!(weapon_colormap_row(false, 128, 1), 1);
    assert_eq!(weapon_colormap_row(false, 0, 0), 31);
    assert_eq!(weapon_colormap_row(true, 0, 0), 0);
}
