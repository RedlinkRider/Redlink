use redlink_definitions::actors::BossDeathEffect;
use redlink_resources::MapNodeChild;

use super::*;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::level::{MapPoint, RuntimeActorSpawn};
use crate::player::{PLAYER_HEIGHT, PlayerBody, PlayerCommand};

type Line = (MapPoint, MapPoint, Option<usize>, Option<usize>, u32);

const DOOR: usize = 0;
const ROOM_A: usize = 1;
const ROOM_B: usize = 2;
const WEST_DOOR_LINE: usize = 0;
const EAST_DOOR_LINE: usize = 1;
const DOOR_OPEN_HEIGHT: f64 = 92.0;

fn p(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

fn lock_for_classic_special(special: i32) -> KeyLock {
    let color = match special {
        26 | 32 => KeyColor::Blue,
        27 | 34 => KeyColor::Yellow,
        28 | 33 => KeyColor::Red,
        _ => unreachable!(),
    };
    KeyLock::Color { color, item: KeyItem::Either }
}

/// Room A (x < 0, ceiling 128) and room B (x > 16, ceiling 96) joined by a
/// 16-unit door sector whose lines face outward into the rooms.
fn corridor(
    door_ceiling: f64,
    start: MapPoint,
    extra: &[Line],
) -> RuntimeLevel {
    let mut lines = vec![
        (p(0., 32.), p(0., -32.), Some(ROOM_A), Some(DOOR), 0),
        (p(16., -32.), p(16., 32.), Some(ROOM_B), Some(DOOR), 0),
        (p(16., -32.), p(0., -32.), Some(DOOR), None, 0),
        (p(0., 32.), p(16., 32.), Some(DOOR), None, 0),
        (p(-128., -32.), p(-128., 32.), Some(ROOM_A), None, 0),
        (p(0., -32.), p(-128., -32.), Some(ROOM_A), None, 0),
        (p(-128., 32.), p(0., 32.), Some(ROOM_A), None, 0),
        (p(144., -32.), p(16., -32.), Some(ROOM_B), None, 0),
        (p(16., 32.), p(144., 32.), Some(ROOM_B), None, 0),
        (p(144., 32.), p(144., -32.), Some(ROOM_B), None, 0),
    ];
    lines.extend_from_slice(extra);
    let north = p(0., 1.);
    let mut level = RuntimeLevel::test_level_with_bsp(
        &[(0., door_ceiling), (0., 128.), (0., 96.)],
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
        start,
    );
    level.set_test_line_special(WEST_DOOR_LINE, 1);
    level.set_test_line_special(EAST_DOOR_LINE, 1);
    level
}

/// A body standing at `position` facing `angle` degrees in `level`'s geometry.
fn body_at(door_ceiling: f64, position: MapPoint, angle: f64) -> PlayerBody {
    let level = corridor(door_ceiling, position, &[]);
    let mut body = PlayerBody::spawn(&level).unwrap();
    body.update(
        &level,
        PlayerCommand {
            yaw_delta_radians: angle.to_radians(),
            ..Default::default()
        },
        0.0,
    );
    body
}

fn door_ceiling(level: &RuntimeLevel) -> f64 {
    level.sectors().nth(DOOR).unwrap().ceiling_height
}

fn door_sector(level: &RuntimeLevel) -> RuntimeSectorId {
    level.point_sector(p(8., 0.)).unwrap()
}

fn run_steps(
    movers: &mut SectorMovers,
    level: &mut RuntimeLevel,
    mut body: Option<&mut PlayerBody>,
    steps: u32,
) {
    let step = movers.rate().step_seconds();
    for _ in 0..steps {
        movers.advance(level, body.as_deref_mut(), step);
    }
}

fn run_seconds(
    movers: &mut SectorMovers,
    level: &mut RuntimeLevel,
    mut body: Option<&mut PlayerBody>,
    seconds: f64,
) {
    let mut remaining = seconds;
    while remaining > 0.0 {
        let slice = remaining.min(0.25);
        movers.advance(level, body.as_deref_mut(), slice);
        remaining -= slice;
    }
}

#[test]
fn use_opens_a_door_to_the_lowest_neighbour_ceiling_less_its_lip() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);

    let outcome = movers.use_line(&mut level, &body);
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
    let mut level = corridor(0., start, &[]);
    let mut body = body_at(0., start, 90.);
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    let elapsed = movers.rate().step_seconds();

    let outcome = crate::step_player(
        &mut level,
        &mut movers,
        &mut body,
        PlayerCommand {
            yaw_delta_radians: -std::f64::consts::FRAC_PI_2,
            ..Default::default()
        },
        true,
        elapsed,
    );

    assert_eq!(
        outcome.use_outcome,
        Some(UseOutcome::DoorStarted {
            line: WEST_DOOR_LINE,
            sector: door_sector(&level),
        }),
    );
    assert_eq!(outcome.exit_request, None);
    assert!(door_ceiling(&level) > 0.0);
}

#[test]
fn open_wait_close_cycle_takes_classic_durations_in_fixed_steps() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    let body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    let sector = door_sector(&level);
    movers.use_line(&mut level, &body);

    // Classic doors move two units per tic.
    run_steps(&mut movers, &mut level, None, 45);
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
}

#[test]
fn door_timing_is_defined_in_seconds_not_steps() {
    // Open 92/70 s, wait 150/35 s, close 92/70 s: about 6.91 s in total.
    for hz in [35.0, 70.0, 140.0] {
        let mut level = corridor(0., p(-40., 0.), &[]);
        let body = PlayerBody::spawn(&level).unwrap();
        let rate = SimulationRate::new(hz).unwrap();
        let mut movers = SectorMovers::new(&level, rate);
        movers.use_line(&mut level, &body);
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
        let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
        movers.use_line(&mut level, &body);
        for &frame in frames {
            movers.advance(&mut level, Some(&mut body), frame);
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
    let user = PlayerBody::spawn(&level).unwrap();
    let mut occupant = body_at(72., p(8., 0.), 0.);
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    let sector = door_sector(&level);
    movers.use_line(&mut level, &user);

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
fn a_closing_door_crushes_a_corpse_under_it_into_gibs() {
    let mut level = corridor(72., p(-40., 0.), &[]);
    let user = PlayerBody::spawn(&level).unwrap();
    let zombieman = level.add_test_monster(p(8., 0.), 3004);
    level.damage_actor(zombieman, 30, None);
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    movers.use_line(&mut level, &user);
    run_steps(&mut movers, &mut level, None, 700);
    assert_eq!(door_ceiling(&level), 0.);
    let label = level.actor(zombieman).and_then(|actor| actor.state());
    assert_eq!(
        label.map(|state| state.label()),
        Some(redlink_definitions::actors::StateLabel::Crush)
    );
}

#[test]
fn player_walks_through_an_opened_door_but_not_a_closed_one() {
    let walk = |open: bool| {
        let mut level = corridor(0., p(-40., 0.), &[]);
        let mut body = PlayerBody::spawn(&level).unwrap();
        let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
        if open {
            movers.use_line(&mut level, &body);
            run_seconds(&mut movers, &mut level, Some(&mut body), 1.5);
        }
        let forward = PlayerCommand { forward: 1.0, ..Default::default() };
        for _ in 0..120 {
            body.update(&level, forward, 1.0 / 60.0);
            movers.advance(&mut level, Some(&mut body), 1.0 / 60.0);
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
        let body = PlayerBody::spawn(&level).unwrap();
        let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
        let outcome = movers.use_line(&mut level, &body);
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
    let body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    assert_eq!(
        movers.use_line(&mut level, &body),
        UseOutcome::Blocked { line: 10 }
    );
    assert_eq!(movers.active_count(), 0);
}

#[test]
fn doors_cannot_be_used_from_the_back_of_their_line() {
    let mut level = corridor(72., p(-40., 0.), &[]);
    let body = body_at(72., p(8., 0.), 0.);
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    assert_eq!(
        movers.use_line(&mut level, &body),
        UseOutcome::WrongSide { line: EAST_DOOR_LINE }
    );
    assert_eq!(movers.active_count(), 0);
}

#[test]
fn using_an_active_door_reverses_it() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    let sector = door_sector(&level);
    movers.use_line(&mut level, &body);
    run_steps(&mut movers, &mut level, Some(&mut body), 30);
    assert_eq!(
        movers.use_line(&mut level, &body),
        UseOutcome::DoorReversed { line: WEST_DOOR_LINE, sector }
    );
    assert_eq!(movers.door_phase(sector), Some(DoorPhase::Closing));
    movers.use_line(&mut level, &body);
    assert_eq!(movers.door_phase(sector), Some(DoorPhase::Opening));
}

#[test]
fn open_stay_doors_remain_open_and_consume_their_special() {
    for special in [31, 118] {
        let mut level = corridor(0., p(-40., 0.), &[]);
        level.set_test_line_special(WEST_DOOR_LINE, special);
        let mut body = PlayerBody::spawn(&level).unwrap();
        let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
        assert!(matches!(
            movers.use_line(&mut level, &body),
            UseOutcome::DoorStarted { .. }
        ));
        assert_eq!(level.line(WEST_DOOR_LINE).unwrap().special.raw, 0);
        run_seconds(&mut movers, &mut level, Some(&mut body), 10.0);
        assert_eq!(movers.active_count(), 0);
        assert_eq!(door_ceiling(&level), DOOR_OPEN_HEIGHT);
        // The consumed line no longer stops the trace, which now reaches
        // the far door line from behind.
        assert_eq!(
            movers.use_line(&mut level, &body),
            UseOutcome::WrongSide { line: EAST_DOOR_LINE }
        );
    }
}

#[test]
fn blazing_doors_open_four_times_faster() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    level.set_test_line_special(WEST_DOOR_LINE, 117);
    let body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    movers.use_line(&mut level, &body);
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
        let body = PlayerBody::spawn(&level).unwrap();
        let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
        assert_eq!(movers.use_line(&mut level, &body), expected);
        run_seconds(&mut movers, &mut level, None, 1.0);
        assert_eq!(door_ceiling(&level), 0.0);
    }
}

#[test]
fn render_heights_interpolate_between_fixed_steps() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    let body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    movers.use_line(&mut level, &body);
    movers.advance(&mut level, None, 1.5 / 35.0);
    assert_eq!(door_ceiling(&level), 2.0);
    let mut heights = Vec::new();
    movers.interpolated_plane_heights(&level, &mut heights);
    assert_eq!(heights.len(), 6);
    assert!((heights[DOOR * 2 + 1] - 1.0).abs() < 1e-4, "{heights:?}");
    assert_eq!(heights[ROOM_A * 2 + 1], 128.0);
}

const WEST_WALL: usize = 4;
const SWITCH_OPEN_STAY: i32 = 103;

/// A body in room A facing the west wall, which carries a switch.
fn facing_switch(
    level: &mut RuntimeLevel,
    special: i32,
    tag: i32,
) -> PlayerBody {
    level.set_test_line_special(WEST_WALL, special);
    level.set_test_line_tag(WEST_WALL, tag);
    body_at(0., p(-100., 0.), 180.)
}

#[test]
fn switches_start_doors_in_tagged_sectors_and_are_consumed() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    level.set_test_sector_tag(DOOR, 5);
    let mut body = facing_switch(&mut level, SWITCH_OPEN_STAY, 5);
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    assert_eq!(
        movers.use_line(&mut level, &body),
        UseOutcome::DoorsStarted { line: WEST_WALL, count: 1 }
    );
    assert_eq!(level.line(WEST_WALL).unwrap().special.raw, 0);
    run_seconds(&mut movers, &mut level, Some(&mut body), 3.0);
    assert_eq!(door_ceiling(&level), DOOR_OPEN_HEIGHT);
    assert_eq!(movers.active_count(), 0);
    assert_eq!(movable_sectors(&level), [DOOR].into());
}

#[test]
fn boss_deaths_blaze_open_doors_tagged_666_and_exit() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    level.set_test_sector_tag(DOOR, 666);
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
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
fn commander_keens_death_opens_doors_tagged_666_at_normal_speed() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    level.set_test_sector_tag(DOOR, 666);
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    movers.start_boss_death(&mut level, BossDeathEffect::OpenDoor { tag: 666 });
    run_seconds(&mut movers, &mut level, None, 1.0);
    assert!(door_ceiling(&level) < DOOR_OPEN_HEIGHT);
    run_seconds(&mut movers, &mut level, None, 1.0);
    assert_eq!(door_ceiling(&level), DOOR_OPEN_HEIGHT);
}

#[test]
fn a_switch_whose_targets_are_busy_keeps_its_special() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    level.set_test_sector_tag(DOOR, 5);
    let user = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    movers.use_line(&mut level, &user);
    let body = facing_switch(&mut level, SWITCH_OPEN_STAY, 5);
    assert_eq!(
        movers.use_line(&mut level, &body),
        UseOutcome::NoEffect { line: WEST_WALL }
    );
    assert_eq!(level.line(WEST_WALL).unwrap().special.raw, SWITCH_OPEN_STAY);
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
        let body = facing_switch(&mut level, SWITCH_OPEN_STAY, 0);
        let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
        assert_eq!(
            movers.use_line(&mut level, &body),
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
    let body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    let sector = door_sector(&level);
    assert_eq!(
        movers.use_line(&mut level, &body),
        UseOutcome::DoorStarted { line: WEST_DOOR_LINE, sector }
    );
    run_steps(&mut movers, &mut level, None, 10);
    assert_eq!(door_ceiling(&level), 40.0);
    // Boom ignores manual use of a busy generalized door.
    assert_eq!(
        movers.use_line(&mut level, &body),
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
    let body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    assert_eq!(
        movers.use_line(&mut level, &body),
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
    let body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    let sector = door_sector(&level);
    movers.use_line(&mut level, &body);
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
    let body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    assert_eq!(
        movers.use_line(&mut level, &body),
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
    body.update(
        &level,
        PlayerCommand {
            yaw_delta_radians: (-90.0_f64).to_radians(),
            ..Default::default()
        },
        0.0,
    );
    (level, body)
}

#[test]
fn opening_snap_downwards_is_undone_when_it_would_squeeze_the_occupant() {
    // The lowest neighbouring ceiling is 58, so the open height is 54:
    // below the standing body's 56.
    let (mut level, mut body) = open_door_with_low_neighbour(58.);
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    assert!(matches!(
        movers.use_line(&mut level, &body),
        UseOutcome::DoorsStarted { count: 1, .. }
    ));
    run_steps(&mut movers, &mut level, Some(&mut body), 2);
    assert_eq!(door_ceiling(&level), 128.);
    // The door still counts as arrived, so an open-stay door is done.
    assert_eq!(movers.active_count(), 0);

    // Without an occupant the classic snap happens.
    let (mut level, body) = open_door_with_low_neighbour(58.);
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    movers.use_line(&mut level, &body);
    run_steps(&mut movers, &mut level, None, 2);
    assert_eq!(door_ceiling(&level), 54.);
}

#[test]
fn opening_snap_downwards_that_leaves_room_is_kept() {
    let (mut level, mut body) = open_door_with_low_neighbour(96.);
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    movers.use_line(&mut level, &body);
    run_steps(&mut movers, &mut level, Some(&mut body), 2);
    assert_eq!(door_ceiling(&level), 92.);
}

#[test]
fn a_switch_that_starts_something_changes_its_texture() {
    // 103 is a one-shot switch: its texture stays changed.
    let mut level = corridor(0., p(-40., 0.), &[]);
    level.set_test_sector_tag(DOOR, 5);
    let mut body = facing_switch(&mut level, SWITCH_OPEN_STAY, 5);
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    assert!(!movers.switch_toggled(WEST_WALL));
    movers.use_line(&mut level, &body);
    run_seconds(&mut movers, &mut level, Some(&mut body), 5.0);
    assert!(movers.switch_toggled(WEST_WALL));

    // 63 is a repeatable switch door: it changes back after a second.
    let mut level = corridor(0., p(-40., 0.), &[]);
    level.set_test_sector_tag(DOOR, 5);
    let mut body = facing_switch(&mut level, 63, 5);
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    movers.use_line(&mut level, &body);
    run_seconds(&mut movers, &mut level, Some(&mut body), 0.9);
    assert!(movers.switch_toggled(WEST_WALL));
    run_seconds(&mut movers, &mut level, Some(&mut body), 0.2);
    assert!(!movers.switch_toggled(WEST_WALL));
}

#[test]
fn switches_without_effect_and_manual_doors_keep_their_texture() {
    // No sector carries the switch's tag, so nothing starts.
    let mut level = corridor(0., p(-40., 0.), &[]);
    let body = facing_switch(&mut level, SWITCH_OPEN_STAY, 9);
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    assert_eq!(
        movers.use_line(&mut level, &body),
        UseOutcome::NoEffect { line: WEST_WALL }
    );
    assert!(!movers.switch_toggled(WEST_WALL));

    // A manual door opens without a switch texture to change.
    let mut level = corridor(0., p(-40., 0.), &[]);
    let body = body_at(0., p(-17., 0.), 0.);
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    assert!(matches!(
        movers.use_line(&mut level, &body),
        UseOutcome::DoorStarted { line: WEST_DOOR_LINE, .. }
    ));
    assert!(!movers.switch_toggled(WEST_DOOR_LINE));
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
        let mut body = PlayerBody::spawn(&level).unwrap();
        let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
        body.update_with_crossings(
            &mut level,
            PlayerCommand { forward, ..Default::default() },
            0.2,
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
fn classic_walk_once_clears_on_failed_attempt_but_repeatable_stays() {
    for busy in [false, true] {
        let mut level = corridor(0., p(-40., 0.), &[]);
        let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
        if busy {
            level.set_test_sector_tag(DOOR, 5);
            let body = PlayerBody::spawn(&level).unwrap();
            assert!(matches!(
                movers.use_line(&mut level, &body),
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
    let mut body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    assert_eq!(
        movers.use_line(&mut level, &body),
        UseOutcome::LightActionTriggered { line }
    );
    assert!(movers.switch_toggled(line));
    run_steps(&mut movers, &mut level, Some(&mut body), 70);
    assert!(!movers.switch_toggled(line));
}

#[test]
fn classic_raise_floor_carries_grounded_body_at_each_rate() {
    for hz in [35., 70., 140.] {
        let mut level = corridor(128., p(8., 0.), &[]);
        let sector = door_sector(&level);
        level.sector_mut(sector).unwrap().floor_height = 8.;
        level.set_test_sector_tag(DOOR, 5);
        let line = WEST_DOOR_LINE;
        level.set_test_line_special(line, 58);
        level.set_test_line_tag(line, 5);
        let mut body = PlayerBody::spawn(&level).unwrap();
        let rate = SimulationRate::new(hz).unwrap();
        let mut movers = SectorMovers::new(&level, rate);
        assert!(movable_sectors(&level).contains(&DOOR));
        movers.cross_line(
            &mut level,
            crate::LineCrossing { line, from_front: true },
        );
        assert!(!level.line(line).unwrap().special.is_special());
        run_steps(&mut movers, &mut level, Some(&mut body), (hz / 35.) as u32);
        assert_eq!(body.feet_z(), 9.);
        run_steps(&mut movers, &mut level, Some(&mut body), hz as u32);
        assert_eq!(level.sector(sector).unwrap().floor_height, 32.);
        assert_eq!(body.feet_z(), 32.);
        assert_eq!(movers.active_count(), 0);
    }
}

#[test]
fn a_raising_floor_lifts_a_corpse_lying_on_it() {
    let mut level = corridor(128., p(-40., 0.), &[]);
    let sector = door_sector(&level);
    level.sector_mut(sector).unwrap().floor_height = 8.;
    let zombieman = level.add_test_monster(p(8., 0.), 3004);
    assert!(level.set_actor_pose(zombieman, p(8., 0.), 8.));
    level.damage_actor(zombieman, 30, None);
    level.set_test_sector_tag(DOOR, 5);
    let line = WEST_DOOR_LINE;
    level.set_test_line_special(line, 58);
    level.set_test_line_tag(line, 5);
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    movers
        .cross_line(&mut level, crate::LineCrossing { line, from_front: true });
    run_steps(&mut movers, &mut level, None, 70);
    assert_eq!(level.sector(sector).unwrap().floor_height, 32.);
    assert_eq!(level.actor(zombieman).unwrap().feet_z(), 32.);
}

#[test]
fn classic_upward_floor_retries_when_clearance_is_blocked() {
    let mut level = corridor(60., p(8., 0.), &[]);
    let sector = door_sector(&level);
    level.set_test_sector_tag(DOOR, 5);
    let line = WEST_DOOR_LINE;
    level.set_test_line_special(line, 58);
    level.set_test_line_tag(line, 5);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    movers.cross_line(
        &mut level,
        crate::LineCrossing { line, from_front: false },
    );
    run_steps(&mut movers, &mut level, Some(&mut body), 20);
    assert_eq!(level.sector(sector).unwrap().floor_height, 4.);
    assert_eq!(body.feet_z(), 4.);
    assert_eq!(movers.active_count(), 1);
    run_steps(&mut movers, &mut level, None, 60);
    assert_eq!(level.sector(sector).unwrap().floor_height, 24.);
    assert_eq!(movers.active_count(), 0);
}

#[test]
fn floor_and_door_share_a_slot_only_in_classic_profiles() {
    for (profile, expected) in
        [(CompatLevel::Doom19, 1), (CompatLevel::Boom, 2)]
    {
        let mut level = corridor(0., p(-40., 0.), &[]);
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            profile,
        ));
        level.set_test_sector_tag(DOOR, 5);
        let line = EAST_DOOR_LINE;
        level.set_test_line_special(line, 58);
        level.set_test_line_tag(line, 5);
        let body = PlayerBody::spawn(&level).unwrap();
        let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
        assert!(matches!(
            movers.use_line(&mut level, &body),
            UseOutcome::DoorStarted { .. }
        ));
        movers.cross_line(
            &mut level,
            crate::LineCrossing { line, from_front: true },
        );
        assert_eq!(movers.active_count(), expected);
        assert!(!level.line(line).unwrap().special.is_special());
    }
}

#[test]
fn classic_floor_destinations_and_speeds_follow_the_tagged_geometry() {
    for (special, adjacent_floor, next, destination) in [
        (5, 80., 33., 96.),
        (19, 16., 31., 16.),
        (36, 16., 28., 24.),
        (38, 16., 31., 0.),
        (119, 80., 33., 80.),
        (130, 80., 36., 80.),
        (92, 80., 33., 56.),
    ] {
        let mut level = corridor(128., p(-40., 0.), &[]);
        let sector = door_sector(&level);
        let adjacent = level.sector_id(ROOM_B).unwrap();
        level.sector_mut(sector).unwrap().floor_height = 32.;
        level.sector_mut(adjacent).unwrap().floor_height = adjacent_floor;
        level.set_test_sector_tag(DOOR, 5);
        let line = WEST_DOOR_LINE;
        level.set_test_line_special(line, special);
        level.set_test_line_tag(line, 5);
        let rate = SimulationRate::new(35.).unwrap();
        let mut movers = SectorMovers::new(&level, rate);
        movers.cross_line(
            &mut level,
            crate::LineCrossing { line, from_front: true },
        );
        run_steps(&mut movers, &mut level, None, 1);
        assert_eq!(
            level.sector(sector).unwrap().floor_height,
            next,
            "special {special}"
        );
        run_steps(&mut movers, &mut level, None, 150);
        assert_eq!(
            level.sector(sector).unwrap().floor_height,
            destination,
            "special {special}"
        );
        assert_eq!(movers.active_count(), 0);
    }
}

#[test]
fn classic_floor_switch_uses_shared_switch_completion() {
    let mut level = corridor(128., p(-40., 0.), &[]);
    let sector = door_sector(&level);
    level.set_test_sector_tag(DOOR, 5);
    let adjacent = level.sector_id(ROOM_B).unwrap();
    level.sector_mut(adjacent).unwrap().floor_height = 24.;
    let body = facing_switch(&mut level, 18, 5);
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    assert_eq!(
        movers.use_line(&mut level, &body),
        UseOutcome::FloorsStarted { line: WEST_WALL, count: 1 }
    );
    assert!(!level.line(WEST_WALL).unwrap().special.is_special());
    assert!(movers.switch_toggled(WEST_WALL));
    run_steps(&mut movers, &mut level, None, 53);
    assert_eq!(level.sector(sector).unwrap().floor_height, 24.);
}

#[test]
fn classic_raise_by_lower_texture_uses_the_cached_height() {
    for (raw, height, destination) in
        [(30, Some(40), 48.), (96, Some(16), 24.), (30, None, 8.)]
    {
        let mut level = corridor(128., p(-40., 0.), &[]);
        let sector = door_sector(&level);
        let state = level.sector_mut(sector).unwrap();
        state.lower_texture_height = height;
        state.floor_height = 8.;
        level.set_test_sector_tag(DOOR, 5);
        let line = WEST_DOOR_LINE;
        level.set_test_line_special(line, raw);
        level.set_test_line_tag(line, 5);
        let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
        movers.cross_line(
            &mut level,
            crate::LineCrossing { line, from_front: true },
        );
        run_steps(&mut movers, &mut level, None, 100);
        assert_eq!(level.sector(sector).unwrap().floor_height, destination);
        assert_eq!(
            level.line(line).unwrap().special.raw,
            if raw == 30 { 0 } else { raw }
        );
    }
}

#[test]
fn floor_transfers_capture_the_model_at_activation() {
    for (special, original, model, applied_immediately) in
        [(37, 32., ROOM_A, false), (59, 0., ROOM_A, true)]
    {
        let mut level = corridor(128., p(-40., 0.), &[]);
        let sector = door_sector(&level);
        let model = level.sector_id(model).unwrap();
        let initial_flat = redlink_resources::LumpName::parse("FLAT1").unwrap();
        let model_flat = redlink_resources::LumpName::parse("FLAT2").unwrap();
        level.sector_mut(sector).unwrap().floor_flat = Some(initial_flat);
        level.sector_mut(sector).unwrap().floor_height = original;
        level.sector_mut(model).unwrap().floor_flat = Some(model_flat);
        level.set_test_sector_light(ROOM_A, 160, 9);
        level.set_test_sector_tag(DOOR, 5);
        let line = WEST_DOOR_LINE;
        level.set_test_line_special(line, special);
        level.set_test_line_tag(line, 5);
        let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
        movers.cross_line(
            &mut level,
            crate::LineCrossing { line, from_front: true },
        );
        let expected =
            if applied_immediately { model_flat } else { initial_flat };
        assert_eq!(level.sector(sector).unwrap().floor_flat, Some(expected));
        assert_eq!(
            level.sector(sector).unwrap().special.secret,
            applied_immediately
        );
        level.sector_mut(model).unwrap().floor_flat = None;
        level.set_test_sector_light(ROOM_A, 160, 0);
        run_steps(&mut movers, &mut level, None, 100);
        assert_eq!(level.sector(sector).unwrap().floor_flat, Some(model_flat));
        assert!(level.sector(sector).unwrap().special.secret);
    }
}

#[test]
fn classic_stairs_follow_oriented_matching_floors_and_carry_the_player() {
    let boundaries = [
        (p(64., -64.), p(64., 64.), Some(0), Some(1), 4),
        (p(96., -64.), p(96., 64.), Some(1), Some(2), 4),
        (p(128., -64.), p(128., 64.), Some(3), Some(2), 4),
        (p(160., -64.), p(160., 64.), Some(2), Some(4), 4),
    ];
    let mut level =
        RuntimeLevel::test_level(&[(0., 128.); 5], &boundaries, p(0., 0.));
    level.set_test_sector_tag(0, 5);
    level.set_test_line_tag(0, 5);
    level.set_test_line_special(0, 8);
    let differing = level.sector_id(4).unwrap();
    level.sector_mut(differing).unwrap().floor_flat =
        Some(redlink_resources::LumpName::parse("OTHER").unwrap());
    assert_eq!(movable_sectors(&level), [0, 1, 2].into());
    let mut body = PlayerBody::spawn(&level).unwrap();
    let rate = SimulationRate::new(35.).unwrap();
    let mut movers = SectorMovers::new(&level, rate);
    movers.cross_line(
        &mut level,
        crate::LineCrossing { line: 0, from_front: true },
    );
    assert_eq!(movers.active_count(), 3);
    assert!(!level.line(0).unwrap().special.is_special());
    run_steps(&mut movers, &mut level, Some(&mut body), 4);
    assert_eq!(body.feet_z(), 1.);
    run_steps(&mut movers, &mut level, Some(&mut body), 100);
    let heights: Vec<_> =
        level.sectors().map(|sector| sector.floor_height).collect();
    assert_eq!(heights, [8., 16., 24., 0., 0.]);
    assert_eq!(body.feet_z(), 8.);
}

#[test]
fn classic_donut_changes_both_heights_and_transfers_the_ring_flat_on_arrival() {
    use redlink_resources::LumpName;
    let boundaries = [
        (p(64., -64.), p(64., 64.), Some(0), Some(1), 4),
        (p(128., -64.), p(128., 64.), Some(1), Some(2), 4),
    ];
    let mut level = RuntimeLevel::test_level(
        &[(64., 128.), (0., 128.), (32., 128.)],
        &boundaries,
        p(0., 0.),
    );
    let ring = level.sector_id(1).unwrap();
    let model = level.sector_id(2).unwrap();
    let flat = LumpName::parse("MODEL").unwrap();
    level.sector_mut(ring).unwrap().special.raw = 9;
    level.sector_mut(model).unwrap().floor_flat = Some(flat);
    level.set_test_sector_tag(0, 5);
    level.set_test_line_tag(0, 5);
    level.set_test_line_special(0, 9);
    assert_eq!(movable_sectors(&level), [0, 1].into());
    assert_eq!(changing_floor_surfaces(&level), [1].into());
    let rate = SimulationRate::new(35.).unwrap();
    let mut movers = SectorMovers::new(&level, rate);
    let body = PlayerBody::spawn(&level).unwrap();
    assert_eq!(
        movers.activate_use(&mut level, 0, true, &body),
        UseOutcome::FloorsStarted { line: 0, count: 2 },
    );
    assert!(!level.line(0).unwrap().special.is_special());
    run_steps(&mut movers, &mut level, None, 1);
    let heights: Vec<_> =
        level.sectors().map(|sector| sector.floor_height).collect();
    assert_eq!(heights, [63.5, 0.5, 32.]);
    assert_ne!(level.sector(ring).unwrap().floor_flat, Some(flat));
    run_steps(&mut movers, &mut level, None, 64);
    let heights: Vec<_> =
        level.sectors().map(|sector| sector.floor_height).collect();
    assert_eq!(heights, [32.; 3]);
    assert_eq!(level.sector(ring).unwrap().floor_flat, Some(flat));
    assert_eq!(level.sector(ring).unwrap().special, SectorSpecial::NONE);
}

#[test]
fn compound_ceiling_action_reserves_the_classic_slot_before_trying_the_floor() {
    let boundaries = [(p(64., -64.), p(64., 64.), Some(0), Some(1), 4)];
    for (profile, expected) in
        [(CompatLevel::Doom19, 32.), (CompatLevel::Boom, 31.)]
    {
        let mut level = RuntimeLevel::test_level(
            &[(32., 128.), (0., 160.)],
            &boundaries,
            p(0., 0.),
        );
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            profile,
        ));
        level.set_test_sector_tag(0, 5);
        level.set_test_line_tag(0, 5);
        level.set_test_line_special(0, 40);
        let rate = SimulationRate::new(35.).unwrap();
        let mut movers = SectorMovers::new(&level, rate);
        movers.cross_line(
            &mut level,
            crate::LineCrossing { line: 0, from_front: true },
        );
        assert!(!level.line(0).unwrap().special.is_special());
        run_steps(&mut movers, &mut level, None, 1);
        let sector = level.sectors().next().unwrap();
        assert_eq!(sector.ceiling_height, 129.);
        assert_eq!(sector.floor_height, expected);
    }
}

#[test]
fn classic_clearance_ceiling_slows_when_blocked_and_can_be_stopped_by_tag() {
    let boundaries = [
        (p(64., -64.), p(64., 64.), Some(0), Some(1), 4),
        (p(96., -64.), p(96., 64.), Some(1), None, 0),
    ];
    let mut level = RuntimeLevel::test_level(
        &[(0., 64.), (0., 128.)],
        &boundaries,
        p(0., 0.),
    );
    level.set_test_sector_tag(0, 5);
    for line in 0..2 {
        level.set_test_line_tag(line, 5);
    }
    level.set_test_line_special(0, 44);
    level.set_test_line_special(1, 74);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let rate = SimulationRate::new(35.).unwrap();
    let mut movers = SectorMovers::new(&level, rate);
    movers.cross_line(
        &mut level,
        crate::LineCrossing { line: 0, from_front: true },
    );
    run_steps(&mut movers, &mut level, Some(&mut body), 9);
    assert_eq!(level.sectors().next().unwrap().ceiling_height, 56.);
    run_steps(&mut movers, &mut level, None, 4);
    assert_eq!(level.sectors().next().unwrap().ceiling_height, 55.5);
    movers.cross_line(
        &mut level,
        crate::LineCrossing { line: 1, from_front: true },
    );
    run_steps(&mut movers, &mut level, None, 10);
    assert_eq!(level.sectors().next().unwrap().ceiling_height, 55.5);
    assert_eq!(movers.active_count(), 1);
    assert!(
        !movers.ceiling_slot_available(&level, level.sector_id(0).unwrap())
    );
}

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
        SectorMovers::new(&level, SimulationRate::new(35.).unwrap());
    let command = PlayerCommand { forward: 1., ..Default::default() };
    body.update_with_crossings(
        &mut level,
        command,
        0.25,
        |level, body, crossing| movers.cross_player_line(level, body, crossing),
    );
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
    for _ in 0..5 {
        body.update(&level, command, 0.1);
    }
    assert_eq!(body.position(), destination);
    body.update(&level, command, 0.1);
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
        SectorMovers::new(&level, SimulationRate::new(35.).unwrap());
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
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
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
        body.update(&level, PlayerCommand::default(), 1.0 / 35.0);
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
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);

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
    let mut movers = SectorMovers::new(&undersized, SimulationRate::DEFAULT);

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
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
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
        body.update(&level, command, 1.0 / 35.0);
        let position = body.position();
        assert!((position.x - destination.x).abs() < 1e-9);
        assert!((position.y - destination.y).abs() < 1e-9);
    }
    body.update(&level, command, 1.0 / 35.0);
    assert!(body.position().y > destination.y);
}

#[test]
fn classic_exit_switch_requests_the_route_and_updates_switch_feedback() {
    for (number, kind) in [(11, ExitKind::Normal), (51, ExitKind::Secret)] {
        let mut level = corridor(0., p(-40., 0.), &[]);
        let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
        level.set_test_line_special(WEST_DOOR_LINE, number);
        let body = PlayerBody::spawn(&level).unwrap();
        assert_eq!(
            movers.activate_use(&mut level, WEST_DOOR_LINE, false, &body),
            UseOutcome::WrongSide { line: WEST_DOOR_LINE },
        );
        assert_eq!(movers.take_exit_request(), None);
        assert_eq!(
            movers.use_line(&mut level, &body),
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
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    let mut body = PlayerBody::spawn(&level).unwrap();
    level.set_test_line_special(WEST_DOOR_LINE, 124);
    body.update_with_crossings(
        &mut level,
        PlayerCommand { forward: 1., ..Default::default() },
        0.25,
        |level, body, crossing| movers.cross_player_line(level, body, crossing),
    );
    assert!(body.position().x >= 0. && body.position().x < 8.);
    assert!(level.line(WEST_DOOR_LINE).unwrap().special.is_special());
    assert_eq!(movers.take_exit_request(), Some(ExitKind::Secret));
}

#[test]
fn classic_shot_actions_move_the_correct_plane_and_request_switch_feedback() {
    for number in [24, 46, 47] {
        let mut level = corridor(80., p(-40., 0.), &[]);
        level.set_test_sector_tag(DOOR, 5);
        level.set_test_line_tag(WEST_DOOR_LINE, 5);
        level.set_test_line_special(WEST_DOOR_LINE, number);
        // Give the platform a higher neighbouring floor.
        let neighbour = level.sector_id(ROOM_A).unwrap();
        level.sector_mut(neighbour).unwrap().floor_height = 8.;
        assert!(movable_sectors(&level).contains(&DOOR));

        let mut movers =
            SectorMovers::new(&level, SimulationRate::new(35.).unwrap());
        if number != 46 {
            assert!(!movers.shoot_line(
                &mut level,
                WEST_DOOR_LINE,
                LineActivator::Monster
            ));
        }
        let activator = if number == 46 {
            LineActivator::Monster
        } else {
            LineActivator::Player
        };
        assert!(movers.shoot_line(&mut level, WEST_DOOR_LINE, activator));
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
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    assert!(movers.shoot_line(
        &mut level,
        WEST_DOOR_LINE,
        LineActivator::Player
    ));
    assert!(movers.switch_toggled(WEST_DOOR_LINE));
    assert!(!level.line(WEST_DOOR_LINE).unwrap().special.is_special());
    assert_eq!(movers.active_count(), 0);
}

#[test]
fn classic_blue_doors_accept_a_blue_skull_collected_during_movement() {
    for number in [26, 133] {
        let mut level = corridor(0., p(-60., 0.), &[]);
        level.set_test_line_special(WEST_DOOR_LINE, number);
        level.set_test_sector_tag(DOOR, 5);
        level.set_test_line_tag(WEST_DOOR_LINE, 5);
        level.set_test_key(p(-60., 0.), 13);
        level.set_test_key(p(-20., 0.), 40);
        let mut body = PlayerBody::spawn(&level).unwrap();
        let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
        let command = PlayerCommand { forward: 1., ..Default::default() };
        body.update_with_crossings(
            &mut level,
            command,
            0.05,
            |level, body, crossing| {
                movers.cross_player_line(level, body, crossing)
            },
        );
        assert_eq!(
            movers.use_line(&mut level, &body),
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
        body.update_with_crossings(
            &mut level,
            command,
            0.25,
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
            movers.use_line(&mut level, &body),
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
        let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);

        body.update_with_crossings(
            &mut level,
            PlayerCommand::default(),
            0.0,
            |_, _, _| std::ops::ControlFlow::Continue(()),
        );

        assert!(body.has_keys_for(KeyLock::Color { color, item }));
        assert_eq!(level.thing_pickup_revision(), 1);
        assert!(matches!(
            movers.use_line(&mut level, &body),
            UseOutcome::DoorStarted { .. }
        ));
    }
}

#[test]
fn every_classic_color_locked_door_rejects_a_missing_key() {
    for special in [26, 27, 28, 32, 33, 34] {
        let mut level = corridor(0., p(-40., 0.), &[]);
        level.set_test_line_special(WEST_DOOR_LINE, special);
        let body = PlayerBody::spawn(&level).unwrap();
        let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);

        assert_eq!(
            movers.use_line(&mut level, &body),
            UseOutcome::Locked {
                line: WEST_DOOR_LINE,
                lock: lock_for_classic_special(special)
            }
        );
        assert_eq!(movers.active_count(), 0);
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
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);

    body.update_with_crossings(
        &mut level,
        PlayerCommand::default(),
        0.0,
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
    body.update_with_crossings(
        &mut level,
        command,
        0.25,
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

    body.update_with_crossings(
        &mut level,
        PlayerCommand::default(),
        0.0,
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
fn dynamic_actors_retain_identity_when_damage_kills_them() {
    let mut level = corridor(128., p(-80., 0.), &[]);
    let id = level
        .spawn_actor(RuntimeActorSpawn {
            position: p(-40., 0.),
            feet_z: 0.,
            radius: 8.,
            height: 24.,
            health: 15,
            solid: true,
        })
        .unwrap();
    assert_eq!(level.damage_actor(id, 10, None), Some(10));
    assert_eq!(level.actor(id).map(|actor| actor.health()), Some(5));
    assert_eq!(level.damage_actor(id, 10, None), Some(5));
    let dead = level.actor(id).unwrap();
    assert!(!dead.is_alive());
    assert!(!dead.is_solid());
    assert_eq!(dead.health(), 0);
    assert_eq!(level.damage_actor(id, 10, None), Some(0));
}

#[test]
fn ceiling_crushers_damage_living_players_but_ignore_dead_players() {
    let make_level = || {
        RuntimeLevel::test_level(
            &[(0., 64.)],
            &[(p(100., -64.), p(100., 64.), Some(0), None, 0)],
            p(0., 0.),
        )
    };
    let rate = SimulationRate::new(35.).unwrap();

    let mut level = make_level();
    level.set_test_sector_tag(0, 9);
    level.set_test_line_tag(0, 9);
    level.set_test_line_special(0, 6);
    let mut player = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&level, rate);
    movers.cross_line(
        &mut level,
        crate::LineCrossing { line: 0, from_front: true },
    );
    run_steps(&mut movers, &mut level, Some(&mut player), 12);
    assert_eq!(player.inventory().health(), 80);
    assert_eq!(
        level.sector(level.sector_id(0).unwrap()).unwrap().ceiling_height,
        40.
    );

    let mut dead_level = make_level();
    dead_level.set_test_sector_tag(0, 9);
    dead_level.set_test_line_tag(0, 9);
    dead_level.set_test_line_special(0, 6);
    let mut dead = PlayerBody::spawn(&dead_level).unwrap();
    dead.apply_damage(100);
    let mut dead_movers = SectorMovers::new(&dead_level, rate);
    dead_movers.cross_line(
        &mut dead_level,
        crate::LineCrossing { line: 0, from_front: true },
    );
    run_steps(&mut dead_movers, &mut dead_level, Some(&mut dead), 28);
    assert_eq!(dead.inventory().health(), 0);
    assert_eq!(
        dead_level
            .sector(dead_level.sector_id(0).unwrap())
            .unwrap()
            .ceiling_height,
        8.
    );
}

#[test]
fn crushing_floors_damage_squeezed_actors_and_skip_corpses() {
    let make_level = || {
        RuntimeLevel::test_level(
            &[(0., 64.)],
            &[(p(100., -64.), p(100., 64.), Some(0), None, 0)],
            p(0., 0.),
        )
    };
    let rate = SimulationRate::new(35.).unwrap();

    let mut level = make_level();
    level.set_test_sector_tag(0, 9);
    level.set_test_line_tag(0, 9);
    level.set_test_line_special(0, 56);
    let actor = level
        .spawn_actor(RuntimeActorSpawn {
            position: p(0., 0.),
            feet_z: 16.,
            radius: 8.,
            height: 32.,
            health: 100,
            solid: true,
        })
        .unwrap();
    let mut movers = SectorMovers::new(&level, rate);
    movers.cross_line(
        &mut level,
        crate::LineCrossing { line: 0, from_front: true },
    );
    run_steps(&mut movers, &mut level, None, 24);
    assert_eq!(level.actor(actor).unwrap().health(), 80);

    let mut dead_level = make_level();
    dead_level.set_test_sector_tag(0, 9);
    dead_level.set_test_line_tag(0, 9);
    dead_level.set_test_line_special(0, 56);
    let corpse = dead_level
        .spawn_actor(RuntimeActorSpawn {
            position: p(0., 0.),
            feet_z: 16.,
            radius: 8.,
            height: 32.,
            health: 0,
            solid: true,
        })
        .unwrap();
    let mut dead_movers = SectorMovers::new(&dead_level, rate);
    dead_movers.cross_line(
        &mut dead_level,
        crate::LineCrossing { line: 0, from_front: true },
    );
    run_steps(&mut dead_movers, &mut dead_level, None, 24);
    assert_eq!(dead_level.actor(corpse).unwrap().health(), 0);
    assert_eq!(
        dead_level
            .sector(dead_level.sector_id(0).unwrap())
            .unwrap()
            .floor_height,
        24.
    );
}

mod monsters;

#[test]
fn timed_door_sectors_close_after_30_seconds_and_open_after_5_minutes() {
    let mut level = corridor(DOOR_OPEN_HEIGHT, p(-40., 0.), &[]);
    level.set_test_sector_light(DOOR, 160, 10);
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    run_seconds(&mut movers, &mut level, None, 29.9);
    assert_eq!(door_ceiling(&level), DOOR_OPEN_HEIGHT);
    run_seconds(&mut movers, &mut level, None, 2.0);
    assert_eq!(door_ceiling(&level), 0.0);
    assert_eq!(movers.door_phase(door_sector(&level)), None);

    let mut level = corridor(0., p(-40., 0.), &[]);
    level.set_test_sector_light(DOOR, 160, 14);
    let mut movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
    run_seconds(&mut movers, &mut level, None, 299.9);
    assert_eq!(door_ceiling(&level), 0.0);
    run_seconds(&mut movers, &mut level, None, 2.0);
    assert_eq!(door_ceiling(&level), DOOR_OPEN_HEIGHT);
    assert!(matches!(
        movers.door_phase(door_sector(&level)),
        Some(DoorPhase::Waiting { .. })
    ));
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
        body.update_with_crossings(
            &mut level,
            forward,
            1.0 / 35.0,
            |_, _, _| std::ops::ControlFlow::Continue(()),
        );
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
        body.update_with_crossings(
            &mut level,
            PlayerCommand::default(),
            0.0,
            |_, _, _| std::ops::ControlFlow::Continue(()),
        );
        let blue =
            KeyLock::Color { color: KeyColor::Blue, item: KeyItem::Card };
        assert_eq!(body.has_keys_for(blue), picked, "{ledge}");
    }
}
