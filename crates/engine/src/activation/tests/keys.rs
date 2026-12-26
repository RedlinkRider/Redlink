use super::*;
use crate::level::SoundOrigin;

fn lock_for_classic_special(special: i32) -> KeyLock {
    let color = match special {
        26 | 32 => KeyColor::Blue,
        27 | 34 => KeyColor::Yellow,
        28 | 33 => KeyColor::Red,
        _ => unreachable!(),
    };
    KeyLock::Color { color, item: KeyItem::Either }
}

#[test]
fn classic_blue_doors_accept_a_blue_skull_collected_during_movement() {
    for number in [26, 133] {
        let mut level = corridor(0., p(-60., 0.), &[]);
        level.set_test_line_special(WEST_DOOR_LINE, number);
        level.set_test_switch_texture(WEST_DOOR_LINE);
        level.set_test_sector_tag(DOOR, 5);
        level.set_test_line_tag(WEST_DOOR_LINE, 5);
        level.set_test_key(p(-60., 0.), 13);
        level.set_test_key(p(-20., 0.), 40);
        let mut body = PlayerBody::spawn(&level).unwrap();
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        let command = PlayerCommand { forward: 1., ..Default::default() };
        body.run_tics_with_crossings(
            &mut level,
            command,
            1,
            |level, body, crossing| {
                movers.cross_player_line(level, body, crossing)
            },
        );
        assert_eq!(
            movers.use_line(&mut level, &mut body),
            UseOutcome::Locked {
                line: WEST_DOOR_LINE,
                lock: KeyLock::Color {
                    color: KeyColor::Blue,
                    item: KeyItem::Either
                }
            }
        );
        assert!(body.has_keys_for(KeyLock::Color {
            color: KeyColor::Red,
            item: KeyItem::Card
        }));
        assert!(!movers.switch_toggled(WEST_DOOR_LINE));
        body.run_tics_with_crossings(
            &mut level,
            command,
            8,
            |level, body, crossing| {
                movers.cross_player_line(level, body, crossing)
            },
        );
        assert!(body.has_keys_for(KeyLock::Color {
            color: KeyColor::Blue,
            item: KeyItem::Skull
        }));
        assert!(!body.has_keys_for(KeyLock::Color {
            color: KeyColor::Blue,
            item: KeyItem::Card
        }));
        assert!(level.keys.is_empty());
        assert!(matches!(
            movers.use_line(&mut level, &mut body),
            UseOutcome::DoorStarted { .. } | UseOutcome::DoorsStarted { .. }
        ));
        assert_eq!(movers.switch_toggled(WEST_DOOR_LINE), number == 133);
        run_steps(&mut movers, &mut level, Some(&mut body), 1);
        assert!(door_ceiling(&level) > 0.);
    }
}

#[test]
fn all_classic_card_and_skull_keys_open_their_matching_locked_doors() {
    let pairs = [
        (5, 26, KeyColor::Blue, KeyItem::Card),
        (6, 27, KeyColor::Yellow, KeyItem::Card),
        (13, 28, KeyColor::Red, KeyItem::Card),
        (40, 32, KeyColor::Blue, KeyItem::Skull),
        (38, 33, KeyColor::Red, KeyItem::Skull),
        (39, 34, KeyColor::Yellow, KeyItem::Skull),
    ];

    for (key_type, special, color, item) in pairs {
        let mut level = corridor(0., p(-40., 0.), &[]);
        level.set_test_line_special(WEST_DOOR_LINE, special);
        level.set_test_key(p(-40., 0.), key_type);
        let mut body = PlayerBody::spawn(&level).unwrap();
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);

        body.run_tics_with_crossings(
            &mut level,
            PlayerCommand::default(),
            0,
            |_, _, _| std::ops::ControlFlow::Continue(()),
        );

        assert!(body.has_keys_for(KeyLock::Color { color, item }));
        assert_eq!(level.thing_pickup_revision(), 1);
        assert!(matches!(
            movers.use_line(&mut level, &mut body),
            UseOutcome::DoorStarted { .. }
        ));
    }
}

#[test]
fn every_classic_color_locked_door_rejects_a_missing_key() {
    for special in [26, 27, 28, 32, 33, 34] {
        let mut level = corridor(0., p(-40., 0.), &[]);
        level.set_test_line_special(WEST_DOOR_LINE, special);
        let mut body = PlayerBody::spawn(&level).unwrap();
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);

        assert_eq!(
            movers.use_line(&mut level, &mut body),
            UseOutcome::Locked {
                line: WEST_DOOR_LINE,
                lock: lock_for_classic_special(special)
            }
        );
        assert_eq!(movers.active_count(), 0);
        let sounds: Vec<_> = level
            .take_sound_events()
            .map(|event| (event.effect, event.position, event.origin))
            .collect();
        assert_eq!(
            sounds,
            [(
                redlink_definitions::SoundEffect::Grunt,
                None,
                SoundOrigin::Player
            )]
        );
    }
}

#[test]
fn key_pickup_reach_and_inventory_feedback_survive_a_player_teleport() {
    let mut level = corridor(128., p(-32., 0.), &[]);
    level.set_test_sector_tag(ROOM_B, 5);
    level.set_test_line_tag(WEST_DOOR_LINE, 5);
    level.set_test_line_special(WEST_DOOR_LINE, 39);
    level.set_test_teleport_destination(p(90., 0.), 90);
    level.set_test_key(p(-32., 0.), 5);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);

    body.run_tics_with_crossings(
        &mut level,
        PlayerCommand::default(),
        0,
        |level, body, crossing| movers.cross_player_line(level, body, crossing),
    );
    assert!(body.has_keys_for(KeyLock::Color {
        color: KeyColor::Blue,
        item: KeyItem::Card
    }));
    assert!(!body.has_keys_for(KeyLock::Color {
        color: KeyColor::Yellow,
        item: KeyItem::Card
    }));
    assert_eq!(level.thing_pickup_revision(), 1);

    let command = PlayerCommand { forward: 1., ..Default::default() };
    body.run_tics_with_crossings(
        &mut level,
        command,
        8,
        |level, body, crossing| movers.cross_player_line(level, body, crossing),
    );
    assert_eq!(body.position(), p(90., 0.));
    assert!(body.has_keys_for(KeyLock::Color {
        color: KeyColor::Blue,
        item: KeyItem::Card
    }));
    assert_eq!(level.thing_pickup_revision(), 1);
}

#[test]
fn key_pickup_uses_the_classic_horizontal_reach_boundary() {
    let mut level = corridor(0., p(-60., 0.), &[]);
    level.set_test_key(p(-25., 0.), 5);
    level.set_test_key(p(-24., 0.), 6);
    let mut body = PlayerBody::spawn(&level).unwrap();

    body.run_tics_with_crossings(
        &mut level,
        PlayerCommand::default(),
        0,
        |_, _, _| std::ops::ControlFlow::Continue(()),
    );

    assert!(body.has_keys_for(KeyLock::Color {
        color: KeyColor::Blue,
        item: KeyItem::Card
    }));
    assert!(!body.has_keys_for(KeyLock::Color {
        color: KeyColor::Yellow,
        item: KeyItem::Card
    }));
    assert_eq!(level.thing_pickup_revision(), 1);
}

#[test]
fn a_key_beyond_a_step_too_high_is_picked_up_by_walking_into_it() {
    let mut level = corridor(128., p(-60., 0.), &[]);
    let door = door_sector(&level);
    level.sector_mut(door).unwrap().floor_height = 40.;
    let room_b = level.point_sector(p(80., 0.)).unwrap();
    level.sector_mut(room_b).unwrap().floor_height = 40.;
    // Out of reach of where the step stops the body, but not of the move
    // the step refuses.
    level.set_test_key(p(20., 0.), 5);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let forward = PlayerCommand { forward: 1.0, ..PlayerCommand::default() };
    for _ in 0..35 {
        body.run_tics_with_crossings(&mut level, forward, 1, |_, _, _| {
            std::ops::ControlFlow::Continue(())
        });
    }
    assert!(body.position().x < -15.0, "the step should stop the body");
    let blue = KeyLock::Color { color: KeyColor::Blue, item: KeyItem::Card };
    assert!(body.has_keys_for(blue));
}

#[test]
fn a_key_on_a_low_ledge_is_picked_up_from_beside_it() {
    for (ledge, picked) in [(16., true), (60., false)] {
        let mut level = corridor(128., p(-20., 0.), &[]);
        let door = door_sector(&level);
        level.sector_mut(door).unwrap().floor_height = ledge;
        level.set_test_key(p(8., 0.), 5);
        let mut body = PlayerBody::spawn(&level).unwrap();
        body.run_tics_with_crossings(
            &mut level,
            PlayerCommand::default(),
            0,
            |_, _, _| std::ops::ControlFlow::Continue(()),
        );
        let blue =
            KeyLock::Color { color: KeyColor::Blue, item: KeyItem::Card };
        assert_eq!(body.has_keys_for(blue), picked, "{ledge}");
    }
}
