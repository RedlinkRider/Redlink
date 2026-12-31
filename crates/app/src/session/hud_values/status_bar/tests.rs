use redlink_engine::PlayerBody;
use redlink_ui::StatusBarValues;

use super::super::recorded::level;
use super::status_bar_values;

fn values(change: impl FnOnce(&mut PlayerBody)) -> StatusBarValues {
    let level = level();
    let mut player = PlayerBody::spawn(&level).unwrap();
    change(&mut player);
    status_bar_values(&level, &player, false)
}

#[test]
fn a_new_player_has_fists_and_a_pistol() {
    let values = values(|_| {});
    assert_eq!((values.health, values.armor, values.full_armor), (100, 0, 100));
    let owned = values.weapons.iter().filter(|it| it.owned);
    assert_eq!(owned.map(|it| it.number).collect::<Vec<_>>(), [0, 1]);
    assert_eq!(values.ready_weapon, 1);
    let [bullets, ..] = values.ammo[..] else { panic!("no ammunition") };
    assert_eq!((bullets.held, bullets.most), (50, 200));
    // The chainsaw shares the slot of the fists, and needs nothing.
    let saw = values.weapons[7];
    assert_eq!((saw.slot, saw.ammo), (1, None));
}
