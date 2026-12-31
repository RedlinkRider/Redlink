use redlink_engine::PlayerBody;

use super::*;
use crate::session::hud_values::recorded::level;

fn armed_player() -> PlayerBody {
    let mut player = PlayerBody::spawn(&level()).unwrap();
    player.give_all_weapons(false);
    player
}

/// The place of the chosen weapon and how far it is from the middle, if the
/// weapons show.
fn shown(
    change: &mut WeaponChange,
    player: &PlayerBody,
    now: f32,
) -> Option<(usize, f32)> {
    let game = GameDefinitions::builtin();
    let carousel = change.carousel(game, player.inventory(), now, false);
    let shows = !carousel.weapons.is_empty();
    shows.then_some((carousel.chosen, carousel.away))
}

#[test]
fn weapons_show_only_around_a_change() {
    let mut player = armed_player();
    let mut change = WeaponChange::default();
    assert_eq!(shown(&mut change, &player, 0.0), None);
    // From the pistol to the rocket launcher, past fist and chainsaw.
    player.select_weapon_slot(5);
    assert_eq!(shown(&mut change, &player, 5.0), Some((6, 2.0)));
    let (_, away) = shown(&mut change, &player, 7.0).unwrap();
    assert!(away > 0.0 && away < 1.0);
    // They wait for the old weapon to go down.
    assert_eq!(shown(&mut change, &player, 20.0), Some((6, 0.0)));
    assert_eq!(shown(&mut change, &player, 36.0), Some((6, 0.0)));
    player.select_weapon_slot(1);
    let (chosen, away) = shown(&mut change, &player, 37.0).unwrap();
    assert!(chosen < 2);
    assert_eq!(away, -2.0);
}

#[test]
fn weapons_leave_when_time_is_up_or_something_hides_them() {
    let mut player = armed_player();
    let game = GameDefinitions::builtin();
    let mut change = WeaponChange::default();
    shown(&mut change, &player, 0.0);
    player.select_weapon_slot(3);
    assert!(shown(&mut change, &player, 1.0).is_some());
    let mut late = change;
    assert_eq!(shown(&mut late, &player, 1.0 + STAYS), None);
    // As after a restart of the level, whose time starts anew.
    let mut early = change;
    assert_eq!(shown(&mut early, &player, 0.0), None);
    let hidden = change.carousel(game, player.inventory(), 2.0, true);
    assert_eq!(hidden, StatusBarCarousel::default());
    assert_eq!(shown(&mut change, &player, 3.0), None);
}
