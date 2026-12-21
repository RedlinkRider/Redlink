use super::*;

#[test]
fn player_teleport_uses_the_accepted_crossing_and_cancels_remaining_motion() {
    let mut level = corridor(128., p(-32., 0.), &[]);
    let destination = p(90., 0.);
    level.set_test_sector_tag(ROOM_B, 5);
    level.set_test_line_tag(WEST_DOOR_LINE, 5);
    level.set_test_line_special(WEST_DOOR_LINE, 39);
    level.set_test_teleport_destination(destination, 90);
    level.set_test_teleport_destination(p(100., 0.), 180);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let mut movers =
        SectorMovers::new(&mut level, SimulationRate::new(35.).unwrap());
    let command = PlayerCommand { forward: 1., ..Default::default() };
    for _ in 0..8 {
        if body.position() == destination {
            break;
        }
        body.run_tics_with_crossings(
            &mut level,
            command,
            1,
            |level, body, crossing| {
                movers.cross_player_line(level, body, crossing)
            },
        );
    }
    assert_eq!(body.position(), destination);
    assert_eq!(body.yaw_radians(), 90_f64.to_radians());
    assert!(!level.line(WEST_DOOR_LINE).unwrap().special.is_special());
    let fog = redlink_definitions::actors::ActorClass::TeleportFog;
    let fogs: Vec<_> = level
        .actors()
        .filter(|actor| {
            actor.state().is_some_and(|state| state.definition().class == fog)
        })
        .map(|fog| fog.position())
        .collect();
    let [behind, ahead] = fogs[..] else { panic!("{fogs:?}") };
    assert!(behind.x > 0. && behind.x < 16. && behind.y == 0.);
    assert!((ahead.x - destination.x).abs() < 1e-9);
    assert!((ahead.y - (destination.y + 20.)).abs() < 1e-9);
    let sounds: Vec<_> = level
        .take_sound_events()
        .filter(|event| {
            event.effect == redlink_definitions::SoundEffect::Teleport
        })
        .map(|event| event.position)
        .collect();
    assert_eq!(sounds, [Some(behind), Some(ahead)]);
    body.run_tics(&level, command, 18);
    assert_eq!(body.position(), destination);
    body.run_tics(&level, command, 1);
    assert!(body.position().y > destination.y);
}

#[test]
fn teleports_reject_backside_and_player_crossing_of_monster_only_lines() {
    let mut level = corridor(128., p(-32., 0.), &[]);
    level.set_test_sector_tag(ROOM_B, 5);
    level.set_test_line_tag(WEST_DOOR_LINE, 5);
    level.set_test_teleport_destination(p(90., 0.), 90);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let start = body;
    let mut movers =
        SectorMovers::new(&mut level, SimulationRate::new(35.).unwrap());
    for (special, from_front, remaining) in
        [(39, false, false), (97, false, true), (125, true, true)]
    {
        level.set_test_line_special(WEST_DOOR_LINE, special);
        assert!(
            movers
                .cross_player_line(
                    &mut level,
                    &mut body,
                    crate::LineCrossing { line: WEST_DOOR_LINE, from_front }
                )
                .is_continue()
        );
        assert_eq!(
            level.line(WEST_DOOR_LINE).unwrap().special.is_special(),
            remaining
        );
        assert_eq!(body, start);
    }
}

#[test]
fn player_teleports_choose_the_first_tagged_sector_and_repeat_when_requested() {
    let mut level = corridor(128., p(-32., 0.), &[]);
    level.set_test_sector_tag(ROOM_A, 5);
    level.set_test_sector_tag(ROOM_B, 5);
    level.set_test_line_tag(WEST_DOOR_LINE, 5);
    level.set_test_line_special(WEST_DOOR_LINE, 97);
    // Thing insertion order differs from sector order. Doom scans tagged
    // sectors first, then the destination thinkers inside each sector.
    level.set_test_teleport_destination(p(90., 0.), 90);
    level.set_test_teleport_destination(p(-80., 0.), 180);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    let crossing =
        crate::LineCrossing { line: WEST_DOOR_LINE, from_front: true };

    assert!(
        movers.cross_player_line(&mut level, &mut body, crossing).is_break()
    );
    assert_eq!(body.position(), p(-80., 0.));
    assert_eq!(body.yaw_radians(), 180_f64.to_radians());
    assert!(level.line(WEST_DOOR_LINE).unwrap().special.is_special());

    // A repeatable line can be crossed again after the movement hold.
    for _ in 0..19 {
        body.run_tics(&level, PlayerCommand::default(), 1);
    }
    assert!(
        movers.cross_player_line(&mut level, &mut body, crossing).is_break()
    );
    assert_eq!(body.position(), p(-80., 0.));
}

#[test]
fn a_player_teleport_kills_a_shootable_actor_on_the_destination() {
    let mut level = corridor(128., p(-32., 0.), &[]);
    level.set_test_sector_tag(ROOM_A, 5);
    level.set_test_sector_tag(ROOM_B, 5);
    level.set_test_line_tag(WEST_DOOR_LINE, 5);
    level.set_test_line_special(WEST_DOOR_LINE, 39);
    level.set_test_teleport_destination(p(90., 0.), 90);
    level.set_test_teleport_destination(p(-80., 0.), 180);
    let victim = level
        .spawn_actor(RuntimeActorSpawn {
            position: p(-80., 0.),
            feet_z: 0.,
            radius: 16.,
            height: 56.,
            health: 100,
            solid: true,
        })
        .unwrap();
    let mut body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);

    assert!(
        movers
            .cross_player_line(
                &mut level,
                &mut body,
                crate::LineCrossing { line: WEST_DOOR_LINE, from_front: true }
            )
            .is_break()
    );
    assert_eq!(body.position(), p(-80., 0.));
    assert_eq!(level.actor(victim).unwrap().health(), 0);
}

#[test]
fn undersized_destinations_fail_without_fallback() {
    let mut undersized = corridor(0., p(-32., 0.), &[]);
    undersized.set_test_sector_tag(DOOR, 5);
    undersized.set_test_sector_tag(ROOM_B, 5);
    undersized.set_test_line_tag(WEST_DOOR_LINE, 5);
    undersized.set_test_line_special(WEST_DOOR_LINE, 97);
    undersized.set_test_teleport_destination(p(90., 0.), 90);
    undersized.set_test_teleport_destination(p(8., 0.), 180);
    let mut body = PlayerBody::spawn(&undersized).unwrap();
    let start = body.position();
    let mut movers =
        SectorMovers::new(&mut undersized, SimulationRate::DEFAULT);

    assert!(
        movers
            .cross_player_line(
                &mut undersized,
                &mut body,
                crate::LineCrossing { line: WEST_DOOR_LINE, from_front: true }
            )
            .is_continue()
    );
    assert_eq!(body.position(), start);
    assert!(undersized.line(WEST_DOOR_LINE).unwrap().special.is_special());
}

#[test]
fn teleport_movement_hold_last_exactly_eighteen_tics() {
    let mut level = corridor(128., p(-32., 0.), &[]);
    level.set_test_sector_tag(ROOM_B, 5);
    level.set_test_line_tag(WEST_DOOR_LINE, 5);
    level.set_test_line_special(WEST_DOOR_LINE, 97);
    let destination = p(90., 0.);
    level.set_test_teleport_destination(destination, 90);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    assert!(
        movers
            .cross_player_line(
                &mut level,
                &mut body,
                crate::LineCrossing { line: WEST_DOOR_LINE, from_front: true }
            )
            .is_break()
    );

    let command = PlayerCommand { forward: 1., ..Default::default() };
    for _ in 0..18 {
        body.run_tics(&level, command, 1);
        let position = body.position();
        assert!((position.x - destination.x).abs() < 1e-9);
        assert!((position.y - destination.y).abs() < 1e-9);
    }
    body.run_tics(&level, command, 1);
    assert!(body.position().y > destination.y);
}
