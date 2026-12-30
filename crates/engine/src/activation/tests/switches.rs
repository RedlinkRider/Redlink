use redlink_definitions::SoundEffect;

use super::*;

#[test]
fn switches_start_doors_in_tagged_sectors_and_are_consumed() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    level.set_test_sector_tag(DOOR, 5);
    let mut body = facing_switch(&mut level, SWITCH_OPEN_STAY, 5);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    assert_eq!(
        movers.use_line(&mut level, &mut body),
        UseOutcome::DoorsStarted { line: WEST_WALL, count: 1 }
    );
    assert_eq!(
        level.take_sound_events().map(|event| event.effect).collect::<Vec<_>>(),
        [SoundEffect::Switch],
    );
    assert_eq!(level.line(WEST_WALL).unwrap().special.raw, 0);
    run_seconds(&mut movers, &mut level, Some(&mut body), 3.0);
    assert_eq!(door_ceiling(&level), DOOR_OPEN_HEIGHT);
    assert_eq!(movers.active_count(), 0);
    assert_eq!(movable_sectors(&level), [DOOR].into());
}

#[test]
fn a_switch_whose_targets_are_busy_keeps_its_special() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    level.set_test_sector_tag(DOOR, 5);
    let mut user = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    movers.use_line(&mut level, &mut user);
    let mut body = facing_switch(&mut level, SWITCH_OPEN_STAY, 5);
    assert_eq!(
        movers.use_line(&mut level, &mut body),
        UseOutcome::NoEffect { line: WEST_WALL }
    );
    assert_eq!(level.take_sound_events().count(), 0);
    assert_eq!(level.line(WEST_WALL).unwrap().special.raw, SWITCH_OPEN_STAY);
}

#[test]
fn a_switch_that_starts_something_changes_its_texture() {
    // 103 is a one-shot switch: its texture stays changed.
    let mut level = corridor(0., p(-40., 0.), &[]);
    level.set_test_sector_tag(DOOR, 5);
    let mut body = facing_switch(&mut level, SWITCH_OPEN_STAY, 5);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    assert!(!movers.switch_toggled(WEST_WALL));
    movers.use_line(&mut level, &mut body);
    run_seconds(&mut movers, &mut level, Some(&mut body), 5.0);
    assert!(movers.switch_toggled(WEST_WALL));

    // 63 is a repeatable switch door: it changes back after a second.
    let mut level = corridor(0., p(-40., 0.), &[]);
    level.set_test_sector_tag(DOOR, 5);
    let mut body = facing_switch(&mut level, 63, 5);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    movers.use_line(&mut level, &mut body);
    run_seconds(&mut movers, &mut level, Some(&mut body), 0.9);
    assert!(movers.switch_toggled(WEST_WALL));
    run_seconds(&mut movers, &mut level, Some(&mut body), 0.2);
    assert!(!movers.switch_toggled(WEST_WALL));
}

#[test]
fn switches_without_effect_and_manual_doors_keep_their_texture() {
    // No sector carries the switch's tag, so nothing starts.
    let mut level = corridor(0., p(-40., 0.), &[]);
    let mut body = facing_switch(&mut level, SWITCH_OPEN_STAY, 9);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    assert_eq!(
        movers.use_line(&mut level, &mut body),
        UseOutcome::NoEffect { line: WEST_WALL }
    );
    assert!(!movers.switch_toggled(WEST_WALL));

    // A manual door leaves the switch texture on its line alone.
    let mut level = corridor(0., p(-40., 0.), &[]);
    level.set_test_switch_texture(WEST_DOOR_LINE);
    let mut body = body_at(0., p(-17., 0.), 0.);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    assert!(matches!(
        movers.use_line(&mut level, &mut body),
        UseOutcome::DoorStarted { line: WEST_DOOR_LINE, .. }
    ));
    assert!(!movers.switch_toggled(WEST_DOOR_LINE));
}

#[test]
fn classic_walk_once_clears_on_failed_attempt_but_repeatable_stays() {
    for busy in [false, true] {
        let mut level = corridor(0., p(-40., 0.), &[]);
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        if busy {
            level.set_test_sector_tag(DOOR, 5);
            let mut body = PlayerBody::spawn(&level).unwrap();
            assert!(matches!(
                movers.use_line(&mut level, &mut body),
                UseOutcome::DoorStarted { .. }
            ));
        }
        let line = EAST_DOOR_LINE;
        level.set_test_line_tag(line, 5);
        for raw in [2, 86] {
            level.set_test_line_special(line, raw);
            movers.cross_line(
                &mut level,
                crate::LineCrossing { line, from_front: true },
            );
            let expected = if raw == 2 { 0 } else { raw };
            assert_eq!(level.line(line).unwrap().special.raw, expected);
            assert_eq!(movers.active_count(), usize::from(busy));
        }
    }
}

#[test]
fn classic_light_button_without_a_tagged_sector_still_resets() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    let line = WEST_DOOR_LINE;
    level.set_test_line_special(line, 138);
    level.set_test_line_tag(line, 5);
    level.set_test_switch_texture(line);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    assert_eq!(
        movers.use_line(&mut level, &mut body),
        UseOutcome::LightActionTriggered { line }
    );
    assert!(movers.switch_toggled(line));
    run_steps(&mut movers, &mut level, Some(&mut body), 70);
    assert!(!movers.switch_toggled(line));
}

#[test]
fn classic_exit_switch_requests_the_route_and_updates_switch_feedback() {
    for (number, kind) in [(11, ExitKind::Normal), (51, ExitKind::Secret)] {
        let mut level = corridor(0., p(-40., 0.), &[]);
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        level.set_test_line_special(WEST_DOOR_LINE, number);
        level.set_test_switch_texture(WEST_DOOR_LINE);
        let mut body = PlayerBody::spawn(&level).unwrap();
        assert_eq!(
            movers.activate_use(&mut level, WEST_DOOR_LINE, false, &mut body),
            UseOutcome::WrongSide { line: WEST_DOOR_LINE },
        );
        assert_eq!(movers.take_exit_request(), None);
        assert_eq!(
            movers.use_line(&mut level, &mut body),
            UseOutcome::ExitRequested { line: WEST_DOOR_LINE, kind },
        );
        assert!(movers.switch_toggled(WEST_DOOR_LINE));
        assert!(!level.line(WEST_DOOR_LINE).unwrap().special.is_special());
        assert_eq!(movers.take_exit_request(), Some(kind));
        assert_eq!(movers.take_exit_request(), None);
    }
}

#[test]
fn crossing_exit_retains_the_special_and_stops_the_movement_update() {
    let mut level = corridor(128., p(-32., 0.), &[]);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    let mut body = PlayerBody::spawn(&level).unwrap();
    level.set_test_line_special(WEST_DOOR_LINE, 124);
    let mut exit = None;
    for _ in 0..8 {
        body.run_tics_with_crossings(
            &mut level,
            PlayerCommand { forward: 1., ..Default::default() },
            1,
            |level, body, crossing| {
                movers.cross_player_line(level, body, crossing)
            },
        );
        exit = movers.take_exit_request();
        if exit.is_some() {
            break;
        }
    }
    assert!(body.position().x >= 0. && body.position().x < 8.);
    assert!(level.line(WEST_DOOR_LINE).unwrap().special.is_special());
    assert_eq!(exit, Some(ExitKind::Secret));
}

#[test]
fn classic_shot_actions_move_the_correct_plane_and_request_switch_feedback() {
    for number in [24, 46, 47] {
        let mut level = corridor(80., p(-40., 0.), &[]);
        level.set_test_sector_tag(DOOR, 5);
        level.set_test_line_tag(WEST_DOOR_LINE, 5);
        level.set_test_line_special(WEST_DOOR_LINE, number);
        level.set_test_switch_texture(WEST_DOOR_LINE);
        // Give the platform a higher neighbouring floor.
        let neighbour = level.sector_id(ROOM_A).unwrap();
        level.sector_mut(neighbour).unwrap().floor_height = 8.;
        assert!(movable_sectors(&level).contains(&DOOR));

        let mut movers =
            SectorMovers::new(&mut level, SimulationRate::new(35.).unwrap());
        if number != 46 {
            assert!(!movers.shoot_line(
                &mut level,
                LineCrossing::at_front(WEST_DOOR_LINE),
                None
            ));
        }
        let player = PlayerBody::spawn(&level).unwrap();
        let shooter = (number != 46).then_some(&player);
        assert!(movers.shoot_line(
            &mut level,
            LineCrossing::at_front(WEST_DOOR_LINE),
            shooter
        ));
        assert!(movers.switch_toggled(WEST_DOOR_LINE));
        assert_eq!(
            level.line(WEST_DOOR_LINE).unwrap().special.is_special(),
            number == 46
        );
        run_steps(&mut movers, &mut level, None, 1);
        let sector = level.sector(door_sector(&level)).unwrap();
        assert_eq!(
            (sector.floor_height, sector.ceiling_height),
            match number {
                24 => (1., 80.),
                46 => (0., 82.),
                _ => (0.5, 80.),
            }
        );
        run_steps(&mut movers, &mut level, None, 34);
        assert_eq!(movers.switch_toggled(WEST_DOOR_LINE), number != 46);
    }
}

#[test]
fn one_shot_impact_changes_feedback_even_without_a_target_sector() {
    let mut level = corridor(128., p(-32., 0.), &[]);
    level.set_test_line_tag(WEST_DOOR_LINE, 5);
    level.set_test_line_special(WEST_DOOR_LINE, 24);
    level.set_test_switch_texture(WEST_DOOR_LINE);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    let player = PlayerBody::spawn(&level).unwrap();
    assert!(movers.shoot_line(
        &mut level,
        LineCrossing::at_front(WEST_DOOR_LINE),
        Some(&player)
    ));
    assert!(movers.switch_toggled(WEST_DOOR_LINE));
    assert!(!level.line(WEST_DOOR_LINE).unwrap().special.is_special());
    assert_eq!(movers.active_count(), 0);
}

/// The west wall used as a switch, or shot, with the special `number` whose
/// tagged sector is the door.
fn press_west_wall(
    level: &mut RuntimeLevel,
    movers: &mut SectorMovers,
    number: i32,
) {
    level.set_test_sector_tag(DOOR, 5);
    level.set_test_line_tag(WEST_WALL, 5);
    level.set_test_line_special(WEST_WALL, number);
    if level.line(WEST_WALL).unwrap().special.trigger.unwrap().activation
        == Activation::Gun
    {
        let player = PlayerBody::spawn(level).unwrap();
        assert!(movers.shoot_line(
            level,
            LineCrossing::at_front(WEST_WALL),
            Some(&player)
        ));
    } else {
        let mut body = body_at(0., p(-100., 0.), 180.);
        assert!(!matches!(
            movers.use_line(level, &mut body),
            UseOutcome::NoEffect { .. }
        ));
    }
}

fn sounds(level: &mut RuntimeLevel) -> Vec<SoundEffect> {
    level.take_sound_events().map(|event| event.effect).collect()
}

#[test]
fn a_line_without_a_switch_texture_acts_without_a_toggle_or_click() {
    // Once and repeatable, used (103, 63) and shot (24, 46).
    for (number, repeatable) in
        [(SWITCH_OPEN_STAY, false), (63, true), (24, false), (46, true)]
    {
        let mut level = corridor(0., p(-40., 0.), &[]);
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        press_west_wall(&mut level, &mut movers, number);
        assert!(!movers.switch_toggled(WEST_WALL), "{number}");
        assert!(!sounds(&mut level).contains(&SoundEffect::Switch), "{number}");
        assert_eq!(
            level.line(WEST_WALL).unwrap().special.is_special(),
            repeatable,
            "{number}"
        );
        // Nothing was pressed, so nothing changes back.
        for _ in 0..40 {
            run_steps(&mut movers, &mut level, None, 1);
            assert!(!movers.switch_toggled(WEST_WALL), "{number}");
            assert!(
                !sounds(&mut level).contains(&SoundEffect::Switch),
                "{number}"
            );
        }
    }
}

#[test]
fn a_repeatable_switch_clicks_when_pressed_and_35_tics_later() {
    for number in [63, 46] {
        let mut level = corridor(0., p(-40., 0.), &[]);
        level.set_test_switch_texture(WEST_WALL);
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        press_west_wall(&mut level, &mut movers, number);
        assert!(movers.switch_toggled(WEST_WALL));
        assert!(sounds(&mut level).contains(&SoundEffect::Switch));
        for tic in 1..=35 {
            run_steps(&mut movers, &mut level, None, 1);
            let reset = tic == 35;
            assert_eq!(
                sounds(&mut level).contains(&SoundEffect::Switch),
                reset,
                "{number} at tic {tic}"
            );
            assert_eq!(movers.switch_toggled(WEST_WALL), !reset);
        }
    }
}

#[test]
fn an_exit_without_a_switch_texture_still_sounds() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    press_west_wall(&mut level, &mut movers, 11);
    assert_eq!(movers.take_exit_request(), Some(ExitKind::Normal));
    assert!(!movers.switch_toggled(WEST_WALL));
    assert_eq!(sounds(&mut level), [SoundEffect::ExitSwitch]);
}

#[test]
fn booms_shot_exits_end_the_level_for_the_player_alone() {
    let profile =
        CompatibilityProfile::new(GameFamily::Doom, CompatLevel::Boom);
    for (number, kind) in [(197, ExitKind::Normal), (198, ExitKind::Secret)] {
        let mut level = corridor(0., p(-40., 0.), &[]);
        level.set_test_profile(profile);
        level.set_test_line_special(WEST_WALL, number);
        level.set_test_switch_texture(WEST_WALL);
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        assert!(!movers.shoot_line(
            &mut level,
            LineCrossing::at_front(WEST_WALL),
            None
        ));
        assert_eq!(movers.take_exit_request(), None);
        let player = PlayerBody::spawn(&level).unwrap();
        assert!(movers.shoot_line(
            &mut level,
            LineCrossing::at_front(WEST_WALL),
            Some(&player)
        ));
        assert_eq!(movers.take_exit_request(), Some(kind));
        assert!(movers.switch_toggled(WEST_WALL));
        assert_eq!(sounds(&mut level), [SoundEffect::Switch]);
        assert!(!level.line(WEST_WALL).unwrap().special.is_special());
    }
}
