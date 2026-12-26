use redlink_definitions::SoundEffect;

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

/// The corridor with `special` on the west door line, whose tag selects a
/// destination in room B facing `angle`. The player walks east over the line.
fn boom_teleporter(
    special: i32,
    angle: u16,
) -> (RuntimeLevel, PlayerBody, SectorMovers) {
    let mut level = corridor(128., p(-20., 8.), &[]);
    level.set_test_profile(CompatibilityProfile::new(
        GameFamily::Doom,
        CompatLevel::Boom,
    ));
    level.set_test_sector_tag(ROOM_B, 5);
    level.set_test_line_tag(WEST_DOOR_LINE, 5);
    level.set_test_line_special(WEST_DOOR_LINE, special);
    level.set_test_line_flags(WEST_DOOR_LINE, 0x0004);
    level.set_test_switch_texture(WEST_DOOR_LINE);
    level.set_test_teleport_destination(DESTINATION, angle);
    let body = PlayerBody::spawn(&level).unwrap();
    let movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    (level, body, movers)
}

const DESTINATION: MapPoint = MapPoint { x: 90., y: 0. };
const OVER_THE_LINE: crate::LineCrossing =
    crate::LineCrossing { line: WEST_DOOR_LINE, from_front: true };

fn line_special(level: &RuntimeLevel) -> i32 {
    level.line(WEST_DOOR_LINE).unwrap().special.raw
}

fn close(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() < 1e-9
}

#[test]
fn a_silent_teleport_keeps_speed_and_height_and_turns_both() {
    // Boom turns by the line's angle less the destination's plus 90, so
    // only a destination square to the line is faced on arrival.
    for (angle, facing) in [(0, 0_f64), (180, -180.), (90, -90.)] {
        let (mut level, mut body, mut movers) = boom_teleporter(208, angle);
        level.set_test_planes(ROOM_B, (16., 96.));
        let forward = PlayerCommand { forward: 1., ..Default::default() };
        body.run_tics(&level, forward, 4);
        level.take_sound_events().count();
        let before = body;
        assert!(
            movers
                .cross_player_line(&mut level, &mut body, OVER_THE_LINE)
                .is_break()
        );
        assert_eq!(body.position(), DESTINATION);
        assert!(close(body.yaw_radians().to_degrees(), facing), "{angle}");
        let speed = before.momentum().x;
        assert!(speed > 0.);
        let (sin, cos) = facing.to_radians().sin_cos();
        assert!(close(body.momentum().x, speed * cos), "{angle}");
        assert!(close(body.momentum().y, speed * sin), "{angle}");
        assert!(close(body.feet_z(), before.feet_z() + 16.));
        for alpha in [0., 1.] {
            let ((position, eye_z, _), (_, eye_before, _)) =
                (body.view_pose(alpha), before.view_pose(alpha));
            assert_eq!(position, DESTINATION);
            assert!(close(eye_z, eye_before + 16.));
        }
        assert_eq!(level.actors().count(), 0);
        assert_eq!(level.take_sound_events().count(), 0);
        // No pause: the next tic already moves.
        body.run_tics(&level, forward, 1);
        assert_ne!(body.position(), DESTINATION);
    }
}

#[test]
fn boom_uses_up_a_walked_teleporter_only_when_it_teleports() {
    let (mut level, mut body, mut movers) = boom_teleporter(207, 0);
    let behind = crate::LineCrossing { from_front: false, ..OVER_THE_LINE };
    let cross = |level: &mut _, body: &mut _, movers: &mut SectorMovers, at| {
        movers.cross_player_line(level, body, at).is_break()
    };
    assert!(!cross(&mut level, &mut body, &mut movers, behind));
    level.set_test_line_tag(WEST_DOOR_LINE, 6);
    assert!(!cross(&mut level, &mut body, &mut movers, OVER_THE_LINE));
    assert_eq!(line_special(&level), 207);
    level.set_test_line_tag(WEST_DOOR_LINE, 5);
    assert!(cross(&mut level, &mut body, &mut movers, OVER_THE_LINE));
    assert_eq!(line_special(&level), 0);
}

#[test]
fn a_teleporter_without_a_tag_finds_a_destination_in_an_untagged_sector() {
    let (mut level, mut body, mut movers) = boom_teleporter(97, 0);
    level.set_test_line_tag(WEST_DOOR_LINE, 0);
    level.set_test_teleport_destination(p(-90., 0.), 0);
    let flow = movers.cross_player_line(&mut level, &mut body, OVER_THE_LINE);
    assert!(flow.is_break());
    assert_eq!(body.position(), p(-90., 0.));
}

#[test]
fn a_used_teleporter_takes_the_player_and_presses_its_switch() {
    for (special, remaining, fogs) in
        [(174, 0, 2), (195, 195, 2), (209, 0, 0), (210, 210, 0)]
    {
        let (mut level, mut body, mut movers) = boom_teleporter(special, 0);
        let outcome = movers.use_line(&mut level, &mut body);
        assert_eq!(outcome, UseOutcome::Teleported { line: WEST_DOOR_LINE });
        assert_eq!(body.position(), DESTINATION, "{special}");
        assert_eq!(line_special(&level), remaining);
        assert_eq!(level.actors().count(), fogs, "{special}");
        assert!(
            level
                .take_sound_events()
                .any(|event| event.effect == SoundEffect::Switch)
        );
    }
}

#[test]
fn a_used_teleporter_without_a_destination_does_nothing() {
    let (mut level, mut body, mut movers) = boom_teleporter(174, 0);
    level.set_test_line_tag(WEST_DOOR_LINE, 6);
    let start = body;
    let outcome = movers.use_line(&mut level, &mut body);
    assert_eq!(outcome, UseOutcome::NoEffect { line: WEST_DOOR_LINE });
    assert_eq!(body, start);
    assert_eq!(line_special(&level), 174);
    assert_eq!(level.take_sound_events().count(), 0);
}

#[test]
fn a_monster_walking_into_a_switch_teleporter_uses_it() {
    for (special, secret, teleports) in
        [(195, 0, true), (210, 0, true), (195, 0x0020, false)]
    {
        let (mut level, mut body, mut movers) = boom_teleporter(special, 0);
        // The doorway shows the player and is too low to pass.
        level.set_test_planes(DOOR, (0., 40.));
        level.set_test_line_flags(WEST_DOOR_LINE, 0x0004 | secret);
        level.set_test_line_flags(EAST_DOOR_LINE, 0x0004);
        assert!(body.teleport_to(&level, p(120., 0.), 180));
        let id = level.add_test_monster(p(-64., 0.), 3004);
        level.set_test_teleport_destination(p(-100., 0.), 0);
        level.set_test_sector_tag(ROOM_B, 0);
        level.set_test_sector_tag(ROOM_A, 5);
        let mut arrived = false;
        for _ in 0..140 {
            run_steps(&mut movers, &mut level, Some(&mut body), 1);
            arrived |= level.actor(id).unwrap().position() == p(-100., 0.);
        }
        assert_eq!(arrived, teleports, "{special}");
    }
}

/// The corridor with `special` on the west door line and its tag on the east
/// one too, 16 units further, which fronts on room B.
fn paired_lines(special: i32) -> (RuntimeLevel, SectorMovers) {
    let mut level = corridor(128., p(-60., 8.), &[]);
    level.set_test_profile(CompatibilityProfile::new(
        GameFamily::Doom,
        CompatLevel::Boom,
    ));
    for line in [WEST_DOOR_LINE, EAST_DOOR_LINE] {
        level.set_test_line_tag(line, 5);
        level.set_test_line_special(line, 0);
        level.set_test_line_flags(line, 0x0004);
    }
    level.set_test_line_special(WEST_DOOR_LINE, special);
    let movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    (level, movers)
}

#[test]
fn a_line_to_line_teleport_does_not_break_the_players_stride() {
    for classic_wall_sliding in [true, false] {
        // Different starts put the crossing at different parts of a tic.
        for start in [-60., -57., -54., -51., -48., -45.] {
            let (mut level, mut movers) = paired_lines(244);
            let mut profile = level.profile();
            profile.flags.classic_wall_sliding = classic_wall_sliding;
            level.set_test_profile(profile);
            level.set_test_line_special(WEST_DOOR_LINE, 244);
            let mut body = PlayerBody::spawn(&level).unwrap();
            assert!(body.teleport_to(&level, p(start, 8.), 0));
            let forward = PlayerCommand { forward: 1., ..Default::default() };
            let stand = PlayerCommand::default();
            body.run_tics(&level, stand, 18);
            // The same walk without the teleport.
            let mut straight = body;
            let mut teleported = false;
            for _ in 0..13 {
                straight.run_tics(&level, forward, 1);
                body.run_tics_with_crossings(
                    &mut level,
                    forward,
                    1,
                    |level, body, crossing| {
                        let flow =
                            movers.cross_player_line(level, body, crossing);
                        teleported |= flow.is_break();
                        flow
                    },
                );
                let ahead = if teleported { 16. } else { 0. };
                for alpha in [0., 0.5, 1.] {
                    let (at, eye_z, yaw) = body.view_pose(alpha);
                    let (at_straight, eye_z_straight, yaw_straight) =
                        straight.view_pose(alpha);
                    assert!(close(at.x, at_straight.x + ahead), "{start}");
                    assert!(close(at.y, at_straight.y), "{start}");
                    assert!(close(eye_z, eye_z_straight), "{start}");
                    assert!(close(yaw.sin(), yaw_straight.sin()));
                }
            }
            assert!(teleported);
        }
    }
}

#[test]
fn a_reversed_line_to_line_teleport_leaves_by_the_back() {
    let (mut level, mut movers) = paired_lines(263);
    let mut body = PlayerBody::spawn(&level).unwrap();
    assert!(body.teleport_to(&level, p(3., 8.), 0));
    let flow = movers.cross_player_line(&mut level, &mut body, OVER_THE_LINE);
    assert!(flow.is_break());
    assert!(close(body.position().x, 13.) && close(body.position().y, -8.));
    assert!(close(body.yaw_radians().cos(), -1.));
}

#[test]
fn a_player_without_room_past_the_exit_line_lands_on_it() {
    // Boom lands the player behind a line that steps down, for the view.
    for (floor, behind) in [(0., false), (-40., true)] {
        let (mut level, mut movers) = paired_lines(243);
        let mut body = PlayerBody::spawn(&level).unwrap();
        assert!(body.teleport_to(&level, p(3., 8.), 0));
        level.set_test_planes(ROOM_B, (floor, floor + 50.));
        let flow =
            movers.cross_player_line(&mut level, &mut body, OVER_THE_LINE);
        assert!(flow.is_break());
        assert!((body.position().x - 16.).abs() < 0.001);
        assert_eq!(body.position().x <= 16., behind);
        assert_eq!(body.feet_z(), 0.);
        assert_eq!(line_special(&level), 0);
    }
}

#[test]
fn a_line_to_line_teleport_needs_a_tag() {
    let (mut level, mut movers) = paired_lines(244);
    let mut body = PlayerBody::spawn(&level).unwrap();
    for line in [WEST_DOOR_LINE, EAST_DOOR_LINE] {
        level.set_test_line_tag(line, 0);
    }
    let flow = movers.cross_player_line(&mut level, &mut body, OVER_THE_LINE);
    assert!(flow.is_continue());
}
