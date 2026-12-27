use super::*;
use crate::level::SoundOrigin;

#[test]
fn use_opens_a_door_to_the_lowest_neighbour_ceiling_less_its_lip() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);

    let outcome = movers.use_line(&mut level, &mut body);
    let sector = door_sector(&level);
    assert_eq!(
        outcome,
        UseOutcome::DoorStarted { line: WEST_DOOR_LINE, sector }
    );
    run_seconds(&mut movers, &mut level, Some(&mut body), 2.0);
    assert_eq!(door_ceiling(&level), DOOR_OPEN_HEIGHT);
    assert!(matches!(
        movers.door_phase(sector),
        Some(DoorPhase::Waiting { .. })
    ));
}

#[test]
fn gameplay_step_uses_the_updated_yaw_then_advances_the_door() {
    let start = p(-40., 0.);
    let level = corridor(0., start, &[]);
    let body = body_at(0., start, 90.);
    let mut world = crate::World::new(level, body);
    let elapsed = SimulationRate::DEFAULT.step_seconds();

    let outcome = world.advance(
        PlayerCommand {
            yaw_delta_radians: -std::f64::consts::FRAC_PI_2,
            ..Default::default()
        },
        true,
        elapsed,
    );

    let level = world.level();
    assert_eq!(
        outcome.use_outcome,
        Some(UseOutcome::DoorStarted {
            line: WEST_DOOR_LINE,
            sector: door_sector(level),
        }),
    );
    assert_eq!(outcome.exit_request, None);
    assert!(door_ceiling(level) > 0.0);
}

#[test]
fn open_wait_close_cycle_takes_classic_durations_in_fixed_steps() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    let sector = door_sector(&level);
    movers.use_line(&mut level, &mut body);

    // Classic doors move two units per tic.
    run_steps(&mut movers, &mut level, None, 45);
    let opening_sounds: Vec<_> = level.take_sound_events().collect();
    assert_eq!(opening_sounds.len(), 1);
    assert_eq!(
        opening_sounds[0].effect,
        redlink_definitions::SoundEffect::DoorOpen
    );
    assert_eq!(door_ceiling(&level), 90.0);
    assert_eq!(movers.door_phase(sector), Some(DoorPhase::Opening));
    run_steps(&mut movers, &mut level, None, 1);
    assert_eq!(
        movers.door_phase(sector),
        Some(DoorPhase::Waiting { remaining_steps: 150 })
    );
    run_steps(&mut movers, &mut level, None, 150);
    assert_eq!(movers.door_phase(sector), Some(DoorPhase::Closing));
    assert_eq!(door_ceiling(&level), DOOR_OPEN_HEIGHT);
    run_steps(&mut movers, &mut level, None, 45);
    assert_eq!(door_ceiling(&level), 2.0);
    run_steps(&mut movers, &mut level, None, 1);
    assert_eq!(door_ceiling(&level), 0.0);
    assert_eq!(movers.active_count(), 0);
    let closing_sounds: Vec<_> = level.take_sound_events().collect();
    assert_eq!(closing_sounds.len(), 1);
    assert_eq!(
        closing_sounds[0].effect,
        redlink_definitions::SoundEffect::DoorClose
    );
}

#[test]
fn door_timing_is_defined_in_seconds_not_steps() {
    // Open 92/70 s, wait 150/35 s, close 92/70 s: about 6.91 s in total.
    for hz in [35.0, 70.0, 140.0] {
        let mut level = corridor(0., p(-40., 0.), &[]);
        let mut body = PlayerBody::spawn(&level).unwrap();
        let rate = SimulationRate::new(hz).unwrap();
        let mut movers = SectorMovers::new(&mut level, rate);
        movers.use_line(&mut level, &mut body);
        run_seconds(&mut movers, &mut level, None, 6.8);
        assert_eq!(movers.active_count(), 1, "{hz} Hz door closed early");
        assert!(door_ceiling(&level) > 0.0);
        run_seconds(&mut movers, &mut level, None, 0.2);
        assert_eq!(movers.active_count(), 0, "{hz} Hz door closed late");
        assert_eq!(door_ceiling(&level), 0.0);
    }
}

#[test]
fn results_do_not_depend_on_frame_partition() {
    let run = |frames: &[f64]| {
        let mut level = corridor(0., p(-40., 0.), &[]);
        let mut body = PlayerBody::spawn(&level).unwrap();
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        movers.use_line(&mut level, &mut body);
        for &frame in frames {
            advance(&mut movers, &mut level, Some(&mut body), frame);
        }
        (door_ceiling(&level), movers.door_phase(door_sector(&level)))
    };
    // 3.005 s is not on a step boundary, so rounding cannot shift a step.
    let mut even = vec![0.25; 12];
    even.push(0.005);
    let even = run(&even);
    let mut irregular = vec![0.0071, 0.2, 0.0004, 0.1425];
    irregular.extend([1.0 / 144.0; 144]);
    irregular.extend([1.0 / 30.0; 30]);
    let total: f64 = irregular.iter().sum();
    let remainder = 3.005 - total;
    irregular.extend([remainder / 4.0; 4]);
    assert_eq!(run(&irregular), even);
}

#[test]
fn closing_door_reopens_instead_of_crushing_the_player() {
    let mut level = corridor(72., p(-40., 0.), &[]);
    let mut user = PlayerBody::spawn(&level).unwrap();
    let mut occupant = body_at(72., p(8., 0.), 0.);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    let sector = door_sector(&level);
    movers.use_line(&mut level, &mut user);

    let mut lowest = f64::INFINITY;
    let mut closed_on_occupant = false;
    let mut reopened = false;
    for _ in 0..700 {
        run_steps(&mut movers, &mut level, Some(&mut occupant), 1);
        lowest = lowest.min(door_ceiling(&level));
        match movers.door_phase(sector) {
            Some(DoorPhase::Closing) => closed_on_occupant = true,
            Some(DoorPhase::Opening) if closed_on_occupant => reopened = true,
            _ => {}
        }
    }
    assert!(closed_on_occupant && reopened);
    assert_eq!(lowest, PLAYER_HEIGHT);
}

#[test]
fn a_blocked_closing_door_announces_its_reversal_as_opening() {
    let mut level = corridor(72., p(-40., 0.), &[]);
    let mut user = PlayerBody::spawn(&level).unwrap();
    let mut occupant = body_at(72., p(8., 0.), 0.);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    movers.use_line(&mut level, &mut user);
    let mut effects = Vec::new();
    for _ in 0..700 {
        run_steps(&mut movers, &mut level, Some(&mut occupant), 1);
        effects.extend(level.take_sound_events().map(|sound| sound.effect));
        if effects.len() >= 3 {
            break;
        }
    }
    use redlink_definitions::SoundEffect::{DoorClose, DoorOpen};
    assert_eq!(effects, [DoorOpen, DoorClose, DoorOpen]);
}

#[test]
fn a_closing_door_crushes_a_corpse_under_it_into_gibs() {
    let mut level = corridor(72., p(-40., 0.), &[]);
    let mut user = PlayerBody::spawn(&level).unwrap();
    let zombieman = level.add_test_monster(p(8., 0.), 3004);
    level.damage_actor(zombieman, 30, None);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    movers.use_line(&mut level, &mut user);
    run_steps(&mut movers, &mut level, None, 700);
    assert_eq!(door_ceiling(&level), 0.);
    let label = level.actor(zombieman).and_then(|actor| actor.state());
    assert_eq!(
        label.map(|state| state.label().unwrap()),
        Some(redlink_definitions::actors::StateLabel::Crush)
    );
}

#[test]
fn player_walks_through_an_opened_door_but_not_a_closed_one() {
    let walk = |open: bool| {
        let mut level = corridor(0., p(-40., 0.), &[]);
        let mut body = PlayerBody::spawn(&level).unwrap();
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        if open {
            movers.use_line(&mut level, &mut body);
            run_seconds(&mut movers, &mut level, Some(&mut body), 1.5);
        }
        let forward = PlayerCommand { forward: 1.0, ..Default::default() };
        for _ in 0..70 {
            body.run_tics(&level, forward, 1);
            movers.tic(&mut level, Some(&mut body));
        }
        body.position().x
    };
    assert!(walk(true) > 40.0, "player did not pass the open door");
    assert!(walk(false) < 0.0, "player passed a closed door");
}

#[test]
fn use_reaches_lines_within_range_only() {
    for (x, reaches) in [(-63.0, true), (-65.0, false)] {
        let mut level = corridor(0., p(x, 0.), &[]);
        let mut body = PlayerBody::spawn(&level).unwrap();
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        let outcome = movers.use_line(&mut level, &mut body);
        assert_eq!(
            matches!(outcome, UseOutcome::DoorStarted { .. }),
            reaches,
            "use from x = {x}: {outcome:?}"
        );
    }
}

#[test]
fn a_wall_in_front_blocks_the_use_trace() {
    let screen = (p(-20., -32.), p(-20., 32.), Some(ROOM_A), None, 0);
    let mut level = corridor(0., p(-40., 0.), &[screen]);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    assert_eq!(
        movers.use_line(&mut level, &mut body),
        UseOutcome::Blocked { line: 10 }
    );
    assert_eq!(movers.active_count(), 0);
    let sounds: Vec<_> = level.take_sound_events().collect();
    assert_eq!(sounds.len(), 1);
    assert_eq!(sounds[0].effect, redlink_definitions::SoundEffect::NoWay);
    assert_eq!(sounds[0].origin, SoundOrigin::Player);
}

#[test]
fn door_sounds_come_from_their_sector_so_they_replace_each_other() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);

    let sector = door_sector(&level);
    movers.use_line(&mut level, &mut body);
    run_steps(&mut movers, &mut level, None, 45);
    let sounds: Vec<_> = level.take_sound_events().collect();
    assert_eq!(sounds.len(), 1);
    assert_eq!(sounds[0].origin, SoundOrigin::Sector(sector));
    assert!(sounds[0].position.is_some());
}

#[test]
fn doors_cannot_be_used_from_the_back_of_their_line() {
    let mut level = corridor(72., p(-40., 0.), &[]);
    let mut body = body_at(72., p(8., 0.), 0.);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    assert_eq!(
        movers.use_line(&mut level, &mut body),
        UseOutcome::WrongSide { line: EAST_DOOR_LINE }
    );
    assert_eq!(movers.active_count(), 0);
}

#[test]
fn using_an_active_door_reverses_it() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    let sector = door_sector(&level);
    movers.use_line(&mut level, &mut body);
    run_steps(&mut movers, &mut level, Some(&mut body), 30);
    assert_eq!(
        movers.use_line(&mut level, &mut body),
        UseOutcome::DoorReversed { line: WEST_DOOR_LINE, sector }
    );
    assert_eq!(movers.door_phase(sector), Some(DoorPhase::Closing));
    movers.use_line(&mut level, &mut body);
    assert_eq!(movers.door_phase(sector), Some(DoorPhase::Opening));
}

#[test]
fn open_stay_doors_remain_open_and_consume_their_special() {
    for special in [31, 118] {
        let mut level = corridor(0., p(-40., 0.), &[]);
        level.set_test_line_special(WEST_DOOR_LINE, special);
        let mut body = PlayerBody::spawn(&level).unwrap();
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        assert!(matches!(
            movers.use_line(&mut level, &mut body),
            UseOutcome::DoorStarted { .. }
        ));
        assert_eq!(level.line(WEST_DOOR_LINE).unwrap().special.raw, 0);
        run_seconds(&mut movers, &mut level, Some(&mut body), 10.0);
        assert_eq!(movers.active_count(), 0);
        assert_eq!(door_ceiling(&level), DOOR_OPEN_HEIGHT);
        // The consumed line no longer stops the trace, which now reaches
        // the far door line from behind.
        assert_eq!(
            movers.use_line(&mut level, &mut body),
            UseOutcome::WrongSide { line: EAST_DOOR_LINE }
        );
    }
}

#[test]
fn a_blazing_door_sounds_as_it_opens_and_closes_and_in_doom_as_it_shuts() {
    use redlink_definitions::SoundEffect::{BlazingDoorClose, BlazingDoorOpen};
    let sounds = [BlazingDoorOpen, BlazingDoorClose, BlazingDoorClose];
    for (compat, count) in [(CompatLevel::Doom19, 3), (CompatLevel::Boom, 2)] {
        let mut level = corridor(0., p(-40., 0.), &[]);
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            compat,
        ));
        level.set_test_line_special(WEST_DOOR_LINE, 117);
        let mut body = PlayerBody::spawn(&level).unwrap();
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        movers.use_line(&mut level, &mut body);
        run_seconds(&mut movers, &mut level, None, 10.0);
        let effects: Vec<_> =
            level.take_sound_events().map(|sound| sound.effect).collect();
        assert_eq!(effects, sounds[..count]);
        assert_eq!(door_ceiling(&level), 0.0);
    }
}

#[test]
fn a_blocked_blazing_door_reopens_with_the_normal_door_sound() {
    let mut level = corridor(72., p(-40., 0.), &[]);
    level.set_test_line_special(WEST_DOOR_LINE, 117);
    let mut user = PlayerBody::spawn(&level).unwrap();
    let mut occupant = body_at(72., p(8., 0.), 0.);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    movers.use_line(&mut level, &mut user);
    let mut effects = Vec::new();
    for _ in 0..700 {
        run_steps(&mut movers, &mut level, Some(&mut occupant), 1);
        effects.extend(level.take_sound_events().map(|sound| sound.effect));
        if effects.len() >= 3 {
            break;
        }
    }
    use redlink_definitions::SoundEffect::{
        BlazingDoorClose, BlazingDoorOpen, DoorOpen,
    };
    assert_eq!(effects, [BlazingDoorOpen, BlazingDoorClose, DoorOpen]);
}

#[test]
fn blazing_doors_open_four_times_faster() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    level.set_test_line_special(WEST_DOOR_LINE, 117);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    movers.use_line(&mut level, &mut body);
    run_steps(&mut movers, &mut level, None, 10);
    assert_eq!(door_ceiling(&level), 80.0);
}

#[test]
fn locked_specials_do_nothing() {
    for (special, expected) in [
        (
            26,
            UseOutcome::Locked {
                line: WEST_DOOR_LINE,
                lock: KeyLock::Color {
                    color: KeyColor::Blue,
                    item: KeyItem::Either,
                },
            },
        ),
        (
            34,
            UseOutcome::Locked {
                line: WEST_DOOR_LINE,
                lock: KeyLock::Color {
                    color: KeyColor::Yellow,
                    item: KeyItem::Either,
                },
            },
        ),
    ] {
        let mut level = corridor(0., p(-40., 0.), &[]);
        level.set_test_line_special(WEST_DOOR_LINE, special);
        let mut body = PlayerBody::spawn(&level).unwrap();
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        assert_eq!(movers.use_line(&mut level, &mut body), expected);
        run_seconds(&mut movers, &mut level, None, 1.0);
        assert_eq!(door_ceiling(&level), 0.0);
    }
}

#[test]
fn render_heights_interpolate_between_fixed_steps() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    movers.use_line(&mut level, &mut body);
    advance(&mut movers, &mut level, None, 1.5 / 35.0);
    assert_eq!(door_ceiling(&level), 2.0);
    let mut heights = Vec::new();
    movers.interpolated_plane_heights(&level, &mut heights);
    assert_eq!(heights.len(), 6);
    assert!((heights[DOOR * 2 + 1] - 1.0).abs() < 1e-4, "{heights:?}");
    assert_eq!(heights[ROOM_A * 2 + 1], 128.0);
}

#[test]
fn boss_deaths_blaze_open_doors_tagged_666_and_exit() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    level.set_test_sector_tag(DOOR, 666);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    movers.start_boss_death(
        &mut level,
        BossDeathEffect::BlazeOpenDoor { tag: 666 },
    );
    run_seconds(&mut movers, &mut level, None, 1.0);
    assert_eq!(door_ceiling(&level), DOOR_OPEN_HEIGHT);
    assert_eq!(movers.take_exit_request(), None);

    movers.start_boss_death(&mut level, BossDeathEffect::ExitLevel);
    assert_eq!(movers.take_exit_request(), Some(ExitKind::Normal));
}

#[test]
fn a_tagged_door_that_is_already_open_opens_silently() {
    let mut level = corridor(DOOR_OPEN_HEIGHT, p(-40., 0.), &[]);
    level.set_test_sector_tag(DOOR, 666);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    movers.start_boss_death(
        &mut level,
        BossDeathEffect::BlazeOpenDoor { tag: 666 },
    );
    run_seconds(&mut movers, &mut level, None, 1.0);
    assert_eq!(level.take_sound_events().count(), 0);
}

#[test]
fn commander_keens_death_opens_doors_tagged_666_at_normal_speed() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    level.set_test_sector_tag(DOOR, 666);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    movers.start_boss_death(&mut level, BossDeathEffect::OpenDoor { tag: 666 });
    run_seconds(&mut movers, &mut level, None, 1.0);
    assert!(door_ceiling(&level) < DOOR_OPEN_HEIGHT);
    run_seconds(&mut movers, &mut level, None, 1.0);
    assert_eq!(door_ceiling(&level), DOOR_OPEN_HEIGHT);
}

#[test]
fn zero_tags_select_untagged_sectors_only_before_boom() {
    for (level_rules, expected) in [
        (
            CompatLevel::Doom19,
            UseOutcome::DoorsStarted { line: WEST_WALL, count: 3 },
        ),
        (CompatLevel::Boom, UseOutcome::NoEffect { line: WEST_WALL }),
    ] {
        let mut level = corridor(0., p(-40., 0.), &[]);
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            level_rules,
        ));
        let mut body = facing_switch(&mut level, SWITCH_OPEN_STAY, 0);
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        assert_eq!(
            movers.use_line(&mut level, &mut body),
            expected,
            "{level_rules:?}"
        );
    }
}

/// Boom generalized push-many door: normal speed (4 units per tic),
/// open-wait-close, 1 s delay.
const GENERALIZED_DOOR: i32 = 0x3C00 | (1 << 3) | 7;

#[test]
fn generalized_manual_doors_use_their_decoded_parameters() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    level.set_test_profile(CompatibilityProfile::new(
        GameFamily::Doom,
        CompatLevel::Boom,
    ));
    level.set_test_line_special(WEST_DOOR_LINE, GENERALIZED_DOOR);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    let sector = door_sector(&level);
    assert_eq!(
        movers.use_line(&mut level, &mut body),
        UseOutcome::DoorStarted { line: WEST_DOOR_LINE, sector }
    );
    run_steps(&mut movers, &mut level, None, 10);
    assert_eq!(door_ceiling(&level), 40.0);
    // Boom ignores manual use of a busy generalized door.
    assert_eq!(
        movers.use_line(&mut level, &mut body),
        UseOutcome::NoEffect { line: WEST_DOOR_LINE }
    );
    assert_eq!(movers.door_phase(sector), Some(DoorPhase::Opening));
    // Open after 92/140 s, then a 1 s wait, then closed after 92/140 s.
    run_seconds(&mut movers, &mut level, None, 2.4);
    assert_eq!(movers.active_count(), 0);
    assert_eq!(door_ceiling(&level), 0.0);
}

#[test]
fn generalized_specials_are_unknown_under_vanilla_rules() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    level.set_test_profile(CompatibilityProfile::new(
        GameFamily::Doom,
        CompatLevel::Doom19,
    ));
    level.set_test_line_special(WEST_DOOR_LINE, GENERALIZED_DOOR);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    assert_eq!(
        movers.use_line(&mut level, &mut body),
        UseOutcome::Unknown { line: WEST_DOOR_LINE, special: GENERALIZED_DOOR }
    );
}

#[test]
fn close_wait_open_doors_return_to_their_starting_height() {
    // Boom push-once, normal speed, close-wait-open, 1 s delay.
    let close_wait_open = 0x3C00 | (2 << 5) | (1 << 3) | 6;
    let mut level = corridor(72., p(-40., 0.), &[]);
    level.set_test_profile(CompatibilityProfile::new(
        GameFamily::Doom,
        CompatLevel::Boom,
    ));
    level.set_test_line_special(WEST_DOOR_LINE, close_wait_open);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    let sector = door_sector(&level);
    movers.use_line(&mut level, &mut body);
    assert_eq!(movers.door_phase(sector), Some(DoorPhase::Closing));
    run_seconds(&mut movers, &mut level, None, 0.6);
    assert_eq!(door_ceiling(&level), 0.0);
    assert!(matches!(
        movers.door_phase(sector),
        Some(DoorPhase::Waiting { .. })
    ));
    run_seconds(&mut movers, &mut level, None, 1.6);
    assert_eq!(door_ceiling(&level), 72.0);
    assert_eq!(movers.active_count(), 0);
}

#[test]
fn walk_triggers_and_locked_doors_are_not_movable_by_use() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    level.set_test_line_special(WEST_DOOR_LINE, 2);
    level.set_test_line_special(EAST_DOOR_LINE, 26);
    level.set_test_sector_tag(DOOR, 5);
    level.set_test_line_tag(WEST_DOOR_LINE, 5);
    assert_eq!(movable_sectors(&level), [DOOR].into());
    let mut body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    assert_eq!(
        movers.use_line(&mut level, &mut body),
        UseOutcome::NotUseActivated { line: WEST_DOOR_LINE }
    );
}

/// A door sector already open to 128 between a 128-high room and a room
/// whose ceiling is `low_ceiling`; the south track is a tagged open-stay
/// switch, and the body stands inside the door sector facing it.
fn open_door_with_low_neighbour(
    low_ceiling: f64,
) -> (RuntimeLevel, PlayerBody) {
    let north = p(0., 1.);
    let lines = [
        (p(0., 32.), p(0., -32.), Some(ROOM_A), Some(DOOR), 0),
        (p(16., -32.), p(16., 32.), Some(ROOM_B), Some(DOOR), 0),
        (p(16., -32.), p(0., -32.), Some(DOOR), None, 0),
        (p(0., 32.), p(16., 32.), Some(DOOR), None, 0),
    ];
    let mut level = RuntimeLevel::test_level_with_bsp(
        &[(0., 128.), (0., 128.), (0., low_ceiling)],
        &lines,
        &[
            (
                p(0., 0.),
                north,
                MapNodeChild::Subsector(1),
                MapNodeChild::Subsector(0),
            ),
            (
                p(16., 0.),
                north,
                MapNodeChild::Subsector(2),
                MapNodeChild::Node(0),
            ),
        ],
        &[ROOM_A, DOOR, ROOM_B],
        p(8., 0.),
    );
    level.set_test_sector_tag(DOOR, 5);
    level.set_test_line_tag(2, 5);
    level.set_test_line_special(2, 103);
    let mut body = PlayerBody::spawn(&level).unwrap();
    body.run_tics(
        &level,
        PlayerCommand {
            yaw_delta_radians: (-90.0_f64).to_radians(),
            ..Default::default()
        },
        0,
    );
    (level, body)
}

#[test]
fn opening_snap_downwards_is_undone_when_it_would_squeeze_the_occupant() {
    // The lowest neighbouring ceiling is 58, so the open height is 54:
    // below the standing body's 56.
    let (mut level, mut body) = open_door_with_low_neighbour(58.);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    assert!(matches!(
        movers.use_line(&mut level, &mut body),
        UseOutcome::DoorsStarted { count: 1, .. }
    ));
    run_steps(&mut movers, &mut level, Some(&mut body), 2);
    assert_eq!(door_ceiling(&level), 128.);
    // The door still counts as arrived, so an open-stay door is done.
    assert_eq!(movers.active_count(), 0);

    // Without an occupant the classic snap happens.
    let (mut level, mut body) = open_door_with_low_neighbour(58.);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    movers.use_line(&mut level, &mut body);
    run_steps(&mut movers, &mut level, None, 2);
    assert_eq!(door_ceiling(&level), 54.);
}

#[test]
fn opening_snap_downwards_that_leaves_room_is_kept() {
    let (mut level, mut body) = open_door_with_low_neighbour(96.);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    movers.use_line(&mut level, &mut body);
    run_steps(&mut movers, &mut level, Some(&mut body), 2);
    assert_eq!(door_ceiling(&level), 92.);
}

#[test]
fn player_crossing_opens_a_tagged_door_from_either_side() {
    let walk_line =
        (p(-48., -32.), p(-48., 32.), Some(ROOM_A), Some(ROOM_A), 0);
    for (start, forward) in [(-60., 1.), (-36., -1.)] {
        let mut level = corridor(0., p(start, 0.), &[walk_line]);
        let line = level.lines().len() - 1;
        level.set_test_sector_tag(DOOR, 5);
        level.set_test_line_tag(line, 5);
        level.set_test_line_special(line, 2);
        level.set_test_switch_texture(line);
        let mut body = PlayerBody::spawn(&level).unwrap();
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        body.run_tics_with_crossings(
            &mut level,
            PlayerCommand { forward, ..Default::default() },
            7,
            |level, _, crossing| {
                movers.cross_line(level, crossing);
                std::ops::ControlFlow::Continue(())
            },
        );
        assert_eq!(
            movers.door_phase(door_sector(&level)),
            Some(DoorPhase::Opening)
        );
        assert_eq!(level.line(line).unwrap().special, LineSpecial::NONE);
        assert!(!movers.switch_toggled(line));
        run_seconds(&mut movers, &mut level, Some(&mut body), 2.);
        assert_eq!(door_ceiling(&level), DOOR_OPEN_HEIGHT);
    }
}

#[test]
fn timed_door_sectors_close_after_30_seconds_and_open_after_5_minutes() {
    let mut level = corridor(DOOR_OPEN_HEIGHT, p(-40., 0.), &[]);
    level.set_test_sector_light(DOOR, 160, 10);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    run_seconds(&mut movers, &mut level, None, 29.9);
    assert_eq!(door_ceiling(&level), DOOR_OPEN_HEIGHT);
    run_seconds(&mut movers, &mut level, None, 2.0);
    assert_eq!(door_ceiling(&level), 0.0);
    assert_eq!(movers.door_phase(door_sector(&level)), None);

    let mut level = corridor(0., p(-40., 0.), &[]);
    level.set_test_sector_light(DOOR, 160, 14);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    run_seconds(&mut movers, &mut level, None, 299.9);
    assert_eq!(door_ceiling(&level), 0.0);
    run_seconds(&mut movers, &mut level, None, 2.0);
    assert_eq!(door_ceiling(&level), DOOR_OPEN_HEIGHT);
    assert!(matches!(
        movers.door_phase(door_sector(&level)),
        Some(DoorPhase::Waiting { .. })
    ));
}

/// A monster of type `type_id` at `x` while the corridor's door closes from
/// its open height; returns the level after `tics`.
fn close_door_on(
    type_id: u16,
    x: f64,
    feet_z: f64,
    tics: u32,
) -> (RuntimeLevel, crate::level::ActorId) {
    let mut level = corridor(DOOR_OPEN_HEIGHT, p(-100., 0.), &[]);
    level.set_test_sector_tag(DOOR, 9);
    level.set_test_line_tag(WEST_WALL, 9);
    level.set_test_line_special(WEST_WALL, 75);
    let id = level.add_test_monster(p(x, 0.), type_id);
    level.set_actor_pose(id, p(x, 0.), feet_z);
    let mut movers =
        SectorMovers::new(&mut level, SimulationRate::new(35.).unwrap());
    let crossing = crate::LineCrossing { line: WEST_WALL, from_front: true };
    movers.cross_line(&mut level, crossing);
    run_steps(&mut movers, &mut level, None, tics);
    (level, id)
}

#[test]
fn a_monster_that_only_reaches_into_a_doorway_stops_the_door() {
    const ZOMBIEMAN: u16 = 3004;
    // A door lowers 2 units per tic and may not squeeze 56 units.
    let (level, _) = close_door_on(ZOMBIEMAN, -10., 0., 100);
    assert_eq!(door_ceiling(&level), 56.);
    let (level, _) = close_door_on(ZOMBIEMAN, -30., 0., 100);
    assert_eq!(door_ceiling(&level), 0.);
}

#[test]
fn a_closing_door_pushes_a_floating_monster_down_before_it_stops() {
    const CACODEMON: u16 = 3005;
    let (level, id) = close_door_on(CACODEMON, 8., 30., 12);
    let ceiling = door_ceiling(&level);
    assert_eq!(ceiling, 68.);
    assert!(level.actor(id).unwrap().feet_z() + 56. <= ceiling + 2.);
    let (level, _) = close_door_on(CACODEMON, 8., 30., 100);
    assert_eq!(door_ceiling(&level), 56.);
}

#[test]
fn a_closing_door_crushes_a_corpse_even_when_a_monster_stops_it() {
    const ZOMBIEMAN: u16 = 3004;
    let mut level = corridor(DOOR_OPEN_HEIGHT, p(-100., 0.), &[]);
    let raised = level.point_sector(p(100., 0.)).unwrap();
    level.sector_mut(raised).unwrap().floor_height = 42.;
    level.set_test_sector_tag(DOOR, 9);
    level.set_test_line_tag(WEST_WALL, 9);
    level.set_test_line_special(WEST_WALL, 75);
    level.add_test_monster(p(-10., 0.), ZOMBIEMAN);
    let corpse = level.add_test_monster(p(26., 0.), ZOMBIEMAN);
    level.damage_actor(corpse, 1000, None);
    let mut movers =
        SectorMovers::new(&mut level, SimulationRate::new(35.).unwrap());
    run_steps(&mut movers, &mut level, None, 40);
    let crossing = crate::LineCrossing { line: WEST_WALL, from_front: true };
    movers.cross_line(&mut level, crossing);
    run_steps(&mut movers, &mut level, None, 40);
    // The corpse, 14 units tall, still fits where the monster holds the
    // door, but not where the door tries to go.
    assert_eq!(door_ceiling(&level), 56.);
    let label = level.actor(corpse).unwrap().state().unwrap().label().unwrap();
    assert_eq!(label, redlink_definitions::actors::StateLabel::Crush);
}

#[test]
fn a_boom_door_lights_the_sectors_its_line_tags_as_it_opens() {
    const RAISE_DOOR: i32 = 1;
    /// A generalized door that opens at 2 units a tic and stays.
    const BOOM_DOOR: i32 = 0x3C00 | 7 | (1 << 5);
    const TAG: i32 = 9;
    let light =
        |level: &RuntimeLevel| level.sectors().nth(DOOR).unwrap().light_level;
    for (rules, special, by_monster, lit) in [
        (CompatLevel::Boom, RAISE_DOOR, false, true),
        (CompatLevel::Boom, RAISE_DOOR, true, true),
        (CompatLevel::Boom, BOOM_DOOR, false, true),
        (CompatLevel::Doom19, RAISE_DOOR, false, false),
    ] {
        let mut level = corridor(0., p(-40., 0.), &[]);
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            rules,
        ));
        level.set_test_line_special(WEST_DOOR_LINE, special);
        level.set_test_line_tag(WEST_DOOR_LINE, TAG);
        level.set_test_sector_tag(DOOR, TAG);
        for (index, light) in [(DOOR, 120), (ROOM_A, 40), (ROOM_B, 200)] {
            level.set_test_sector_light(index, light, 0);
        }
        let mut body = PlayerBody::spawn(&level).unwrap();
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        if by_monster {
            movers.open_door_for_monster(&level, WEST_DOOR_LINE);
        } else {
            movers.use_line(&mut level, &mut body);
        }
        // The door has opened 24 of its 92 units.
        run_steps(&mut movers, &mut level, None, 12);
        let partway = 40 + (200 - 40) * 24 / 92;
        assert_eq!(light(&level), if lit { partway } else { 120 });
        run_steps(&mut movers, &mut level, None, 40);
        assert_eq!(light(&level), if lit { 200 } else { 120 });
        // The raised doors close after a wait of 150 tics.
        run_steps(&mut movers, &mut level, None, 200);
        let end = match (lit, special) {
            (false, _) => 120,
            (true, BOOM_DOOR) => 200,
            (true, _) => 40,
        };
        assert_eq!(light(&level), end);
    }
}

#[test]
fn a_door_opened_by_its_tag_lights_nothing() {
    const SWITCH_RAISE_DOOR: i32 = 63;
    let mut level = corridor(0., p(-40., 0.), &[]);
    level.set_test_profile(CompatibilityProfile::new(
        GameFamily::Doom,
        CompatLevel::Boom,
    ));
    level.set_test_line_special(WEST_DOOR_LINE, SWITCH_RAISE_DOOR);
    level.set_test_line_tag(WEST_DOOR_LINE, 9);
    level.set_test_sector_tag(DOOR, 9);
    level.set_test_sector_light(DOOR, 40, 0);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    movers.use_line(&mut level, &mut body);
    run_steps(&mut movers, &mut level, None, 60);
    assert_eq!(door_ceiling(&level), DOOR_OPEN_HEIGHT);
    assert_eq!(level.sectors().nth(DOOR).unwrap().light_level, 40);
}
