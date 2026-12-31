use super::World;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::{
    BeholdPower, ExitKind, MapPoint, MusicChange, PlayerBody, PlayerCommand,
    RuntimeLevel, SimulationRate, SongChange, TicCommand, TicInput,
};
use std::f64::consts::{PI, TAU};

mod loose_things;
mod saved;
mod shot_lines;

const IMP: u16 = 3001;
const DEMON: u16 = 3002;
const ZOMBIEMAN: u16 = 3004;
const SHOTGUN_GUY: u16 = 9;
const TICS: u32 = 700;
/// Tics between comparisons, since formatting the whole state is slow.
const COMPARE_TICS: u32 = 35;

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

/// A room with monsters of several kinds around the player.
fn world() -> World {
    let lines = [
        (point(-512., -512.), point(512., -512.), Some(0), None, 0),
        (point(512., -512.), point(512., 512.), Some(0), None, 0),
        (point(512., 512.), point(-512., 512.), Some(0), None, 0),
        (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
    ];
    let mut level =
        RuntimeLevel::test_level(&[(0., 128.)], &lines, point(-300., 0.));
    for (position, type_id) in [
        (point(200., 150.), IMP),
        (point(200., -150.), IMP),
        (point(300., 0.), ZOMBIEMAN),
        (point(250., 100.), SHOTGUN_GUY),
        (point(100., -200.), DEMON),
    ] {
        level.add_test_monster(position, type_id);
    }
    let body = PlayerBody::spawn(&level).unwrap();
    World::new(level, body)
}

/// The scripted player: firing throughout, walking half of each 4
/// seconds and turning slowly.
fn command(tic: u32) -> PlayerCommand {
    PlayerCommand {
        forward: if tic % 140 < 70 { 1.0 } else { 0.0 },
        yaw_delta_radians: 0.01,
        ..Default::default()
    }
}

fn state(world: &World) -> String {
    format!("{world:#?}")
}

fn split_field(line: &str) -> (&str, &str) {
    let line = line.trim().trim_end_matches(',');
    line.split_once(": ").unwrap_or(("", line))
}

/// The field path and both values of the first line that differs between
/// two pretty `Debug` outputs.
fn first_difference(left: &str, right: &str) -> Option<String> {
    let mut path: Vec<&str> = Vec::new();
    for (left_line, right_line) in left.lines().zip(right.lines()) {
        let depth = (left_line.len() - left_line.trim_start().len()) / 4;
        path.truncate(depth);
        let (name, left_value) = split_field(left_line);
        if left_line != right_line {
            path.push(name);
            let path: Vec<_> =
                path.into_iter().filter(|name| !name.is_empty()).collect();
            let path = path.join(".");
            let right_value = split_field(right_line).1;
            return Some(format!("{path}: {left_value} != {right_value}"));
        }
        if left_value.ends_with(['{', '[', '(']) {
            let opener = left_value.trim_end_matches(['{', '[', '(', ' ']);
            path.push(if name.is_empty() { opener } else { name });
        }
    }
    (left.lines().count() != right.lines().count())
        .then(|| "the states differ in length".to_owned())
}

#[test]
fn two_runs_of_the_same_world_stay_identical() {
    let mut first = world();
    let mut second = world();
    let step = SimulationRate::DEFAULT.step_seconds();
    for tic in 0..TICS {
        for world in [&mut first, &mut second] {
            world.body_mut().hold_attack(true);
            world.advance(command(tic), false, step);
        }
        if (tic + 1) % COMPARE_TICS == 0
            && let Some(difference) =
                first_difference(&state(&first), &state(&second))
        {
            panic!("by tic {tic}: {difference}");
        }
    }
    assert!(
        first.level().kill_totals().0 > 0,
        "the run should see some combat"
    );
}

#[test]
fn the_first_difference_names_its_field_path() {
    let left = "Body {\n    position: Point {\n        x: 1.0,\n    },\n}";
    let right = "Body {\n    position: Point {\n        x: 2.0,\n    },\n}";
    assert_eq!(
        first_difference(left, right).as_deref(),
        Some("Body.position.x: 1.0 != 2.0")
    );
    assert_eq!(first_difference(left, left), None);
}

/// Light, idle frames and level time of a blinking room with a sleeping
/// monster, after each tic once `prepare` changed the player.
fn blinking_room(prepare: impl Fn(&mut PlayerBody)) -> Vec<String> {
    let lines = [(point(0., -512.), point(0., 512.), Some(0), Some(1), 0)];
    let mut level = RuntimeLevel::test_level(
        &[(0., 128.), (0., 128.)],
        &lines,
        point(-300., 0.),
    );
    // Type 13 blinks: dark 15 tics, bright 5.
    level.set_test_sector_light(0, 200, 13);
    level.set_test_sector_light(1, 96, 0);
    // It faces east, away from the player.
    let sleeper = level.add_test_monster(point(300., 0.), ZOMBIEMAN);
    let mut body = PlayerBody::spawn(&level).unwrap();
    prepare(&mut body);
    let mut world = World::new(level, body);
    (0..80)
        .map(|_| {
            let step = SimulationRate::DEFAULT.step_seconds();
            world.advance(PlayerCommand::default(), false, step);
            let level = world.level();
            let state = level.actor(sleeper).unwrap().state().unwrap();
            format!(
                "{} {:?} {} {}",
                level.sectors().next().unwrap().light_level,
                state.sprite_frame(),
                state.tics(),
                world.movers().level_tics()
            )
        })
        .collect()
}

#[test]
fn no_power_cheat_or_death_stops_animation() {
    let plain = blinking_room(|_| {});
    let frames = |marker: &str| {
        plain.iter().filter(|line| line.contains(marker)).count()
    };
    assert!(frames("'A'") > 20 && frames("'B'") > 20, "{plain:?}");
    assert!(plain.iter().any(|line| line.starts_with("96 ")));
    assert!(plain.iter().any(|line| line.starts_with("200 ")));
    for power in [
        BeholdPower::Invulnerability,
        BeholdPower::Strength,
        BeholdPower::Invisibility,
        BeholdPower::RadiationSuit,
        BeholdPower::ComputerMap,
        BeholdPower::LightAmplification,
    ] {
        assert_eq!(blinking_room(|body| body.toggle_power(power)), plain);
    }
    let god = blinking_room(|body| _ = body.toggle_god_mode());
    assert_eq!(god, plain);
    let clip = blinking_room(|body| _ = body.toggle_no_clipping());
    assert_eq!(clip, plain);
    assert_eq!(blinking_room(|body| _ = body.apply_damage(200)), plain);
}

#[test]
fn use_restarts_the_level_for_a_dead_player_only() {
    let step = SimulationRate::DEFAULT.step_seconds();
    let mut world = world();
    assert_eq!(world.advance(command(0), true, step).restart, None);
    world.body_mut().apply_damage(1000);
    let outcome = world.advance(command(0), false, step);
    assert_eq!(outcome.restart, None);
    assert!(!world.body().is_alive());

    let outcome = world.advance(command(0), true, step);
    assert_eq!(outcome.restart, Some(Ok(())));
    assert_eq!(outcome.use_outcome, None);
    assert!(world.body().is_alive());
    assert_eq!(world.body().position(), point(-300., 0.));
    assert_eq!(world.movers().level_tics(), 0);
    assert_eq!(world.level().kill_totals().0, 0);
}

/// Whether each of `tics` tics restarted the world for a dead player who
/// clicks as `held` says, with a use asked for on the tics in `uses`.
fn restarts(held: impl Fn(u32) -> PlayerCommand, uses: &[u32]) -> Vec<u32> {
    let mut world = world();
    world.tick(PlayerCommand::default(), false);
    world.tick(PlayerCommand::default(), false);
    let alive = |world: &World| world.body().is_alive();
    assert!(alive(&world));
    (0..14)
        .filter(|tic| {
            if *tic == 1 {
                world.body_mut().apply_damage(1000);
            }
            let used = uses.contains(tic);
            world.tick(held(*tic), used).restart == Some(Ok(()))
        })
        .collect()
}

/// Whether the button is held on `tic`: pressed on tics 2 and 8.
const fn clicking(tic: u32) -> bool {
    matches!(tic, 2..5 | 8..11)
}

#[test]
fn a_double_click_of_either_button_is_a_use_even_for_a_dead_player() {
    let forward = |tic| PlayerCommand {
        mouse_forward_held: clicking(tic),
        ..Default::default()
    };
    let strafe = |tic| PlayerCommand {
        mouse_strafe_held: clicking(tic),
        ..Default::default()
    };
    assert_eq!(restarts(forward, &[]), [8]);
    assert_eq!(restarts(strafe, &[]), [8]);
    assert_eq!(restarts(|_| PlayerCommand::default(), &[]), [0_u32; 0]);
    let one_each = |tic| PlayerCommand {
        mouse_forward_held: matches!(tic, 2..5),
        mouse_strafe_held: matches!(tic, 8..11),
        ..Default::default()
    };
    assert_eq!(restarts(one_each, &[]), [0_u32; 0]);
}

#[test]
fn a_use_forgets_the_forward_clicks_only() {
    let use_tics = |button: fn(&mut PlayerCommand) -> &mut bool| {
        let mut world = world();
        world.tick(PlayerCommand::default(), false);
        world.tick(PlayerCommand::default(), false);
        (2..14)
            .filter(|tic| {
                let mut command = PlayerCommand::default();
                *button(&mut command) = clicking(*tic);
                world.tick(command, *tic == 6).use_outcome.is_some()
            })
            .collect::<Vec<u32>>()
    };
    assert_eq!(use_tics(|command| &mut command.mouse_forward_held), [6]);
    assert_eq!(use_tics(|command| &mut command.mouse_strafe_held), [6, 8]);
}

#[test]
fn a_body_sliding_over_an_exit_starts_the_next_level_fresh() {
    const WALK_OVER_EXIT: i32 = 52;
    let lines = [(point(0., 512.), point(0., -512.), Some(0), Some(1), 0)];
    let mut level = RuntimeLevel::test_level(
        &[(0., 128.), (0., 128.)],
        &lines,
        point(-40., 0.),
    );
    level.set_test_line_special(0, WALK_OVER_EXIT);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let fresh = body.inventory();
    body.give_all_weapons(true);
    body.apply_damage(1000);
    body.thrust([12., 0.]);
    let mut world = World::new(level, body);

    let step = SimulationRate::DEFAULT.step_seconds();
    let exit = (0..35).find_map(|_| {
        world.advance(PlayerCommand::default(), false, step).exit_request
    });

    assert_eq!(exit, Some(ExitKind::Normal));
    assert!(!world.body().is_alive());
    let next = PlayerBody::spawn_with_inventory(
        world.level(),
        world.body().inventory_for_next_level(),
    )
    .unwrap();
    assert_eq!(next.inventory(), fresh);
}

#[test]
fn a_reset_exit_leaves_the_inventory_behind_if_it_comes_first() {
    for (specials, resets) in [([2069, 52], true), ([52, 2069], false)] {
        let at = |x| (point(x, 512.), point(x, -512.), Some(0), Some(0), 0);
        let mut level = RuntimeLevel::test_level(
            &[(0., 128.)],
            &[at(0.), at(1.)],
            point(-20., 0.),
        );
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            CompatLevel::Id24,
        ));
        for (line, special) in specials.into_iter().enumerate() {
            level.set_test_line_special(line, special);
        }
        let mut body = PlayerBody::spawn(&level).unwrap();
        let fresh = body.inventory();
        body.give_all_weapons(true);
        body.apply_damage(30);
        body.thrust([12., 0.]);
        let mut world = World::new(level, body);

        let step = SimulationRate::DEFAULT.step_seconds();
        let exit = (0..35).find_map(|_| {
            world.advance(PlayerCommand::default(), false, step).exit_request
        });
        assert_eq!(exit, Some(ExitKind::Normal));
        // The status bar keeps showing it until the level is gone.
        let carried = world.body().inventory();
        assert!(carried.health() < 100);
        let next = PlayerBody::spawn_with_inventory(
            world.level(),
            world.body().inventory_for_next_level(),
        )
        .unwrap();
        let expected = if resets { fresh } else { carried.for_next_level() };
        assert_eq!(next.inventory(), expected);
    }
}

#[test]
fn a_music_line_tells_from_which_side_it_was_set_off() {
    let step = SimulationRate::DEFAULT.step_seconds();
    // Crossed, used and shot.
    for (special, once) in [
        (2057, true),
        (2058, false),
        (2060, false),
        (2061, true),
        (2062, false),
    ] {
        for from_front in [true, false] {
            let (start, end) = (point(0., 512.), point(0., -512.));
            let ends = if from_front { (start, end) } else { (end, start) };
            let mut level = RuntimeLevel::test_level(
                &[(0., 128.)],
                &[
                    (ends.0, ends.1, Some(0), Some(0), 4),
                    (point(300., 512.), point(300., -512.), Some(0), None, 0),
                ],
                point(-20., 0.),
            );
            level.set_test_profile(CompatibilityProfile::new(
                GameFamily::Doom,
                CompatLevel::Mbf21,
            ));
            level.set_test_line_special(0, special);
            let mut body = PlayerBody::spawn(&level).unwrap();
            let used = special == 2060;
            if special < 2059 {
                body.thrust([12., 0.]);
            }
            body.hold_attack(special > 2060);
            let mut world = World::new(level, body);
            let songs: Vec<_> = (0..20)
                .flat_map(|tic| {
                    let command = PlayerCommand::default();
                    let uses = used && tic == 0;
                    world.advance(command, uses, step).music_changes
                })
                .collect();
            let change = SongChange { looping: true, resets: false };
            let song = MusicChange { line: 0, from_front, change };
            // A line is used from its front only.
            let expected =
                if used && !from_front { vec![] } else { vec![song] };
            assert_eq!(songs, expected, "{special} {from_front}");
            let special_left = world.level().line(0).unwrap().special;
            assert_eq!(special_left.is_special(), !once, "{special}");
        }
    }
}

/// Source: `G_Ticker` handles `ga_completed` before another tic runs.
#[test]
fn a_frame_of_several_tics_stops_at_the_exit_tic() {
    const WALK_OVER_EXIT: i32 = 52;
    let exit_hall = || {
        let lines = [(point(0., 512.), point(0., -512.), Some(0), Some(1), 0)];
        let mut level = RuntimeLevel::test_level(
            &[(0., 128.), (0., 128.)],
            &lines,
            point(-10., 0.),
        );
        level.set_test_line_special(0, WALK_OVER_EXIT);
        let body = PlayerBody::spawn(&level).unwrap();
        World::new(level, body)
    };
    let command = PlayerCommand {
        input: TicInput { forward: true, run: true, ..TicInput::default() },
        ..Default::default()
    };
    let step = SimulationRate::DEFAULT.step_seconds();

    let mut by_tic = exit_hall();
    let exit =
        (0..35).find_map(|_| by_tic.advance(command, false, step).exit_request);
    let mut by_frame = exit_hall();
    let frame_exit = by_frame.advance(command, false, 0.25).exit_request;

    assert_eq!(exit, Some(ExitKind::Normal));
    assert_eq!(frame_exit, exit);
    let tics = by_tic.movers().level_tics();
    assert!(tics < 8, "the exit came only after {tics} tics");
    assert_eq!(by_frame.movers().level_tics(), tics);
    assert_eq!(by_frame.body().position(), by_tic.body().position());
}

#[test]
fn a_paused_world_stands_still() {
    let step = SimulationRate::DEFAULT.step_seconds();
    let mut world = world();
    world.advance(command(0), false, step);
    world.set_paused(true);
    let before = state(&world);
    for tic in 0..35 {
        assert_eq!(
            world.advance(command(tic), true, step),
            crate::TicOutcome::default()
        );
    }
    assert!(world.is_paused());
    assert_eq!(first_difference(&before, &state(&world)), None);
    world.set_paused(false);
    world.advance(command(0), false, step);
    assert_eq!(world.movers().level_tics(), 2);
}

#[test]
fn play_is_the_same_whatever_the_frame_rate() {
    let tic = SimulationRate::DEFAULT.step_seconds();
    let play = |frame: f64, frames: u32| {
        let mut world = world();
        world.body_mut().hold_attack(true);
        let command = PlayerCommand { forward: 1.0, ..Default::default() };
        for _ in 0..frames {
            world.advance(command, false, frame);
        }
        format!("{:#?}\n{:#?}", world.level(), world.body())
    };
    let one_tic_frames = play(tic, 140);
    let two_tic_frames = play(2.0 * tic, 70);
    let half_tic_frames = play(tic / 2.0, 280);
    assert_eq!(first_difference(&one_tic_frames, &two_tic_frames), None);
    assert_eq!(first_difference(&one_tic_frames, &half_tic_frames), None);
}

#[test]
fn the_view_moves_between_tics_on_the_world_clock() {
    let tic = SimulationRate::DEFAULT.step_seconds();
    let mut world = world();
    let command = PlayerCommand { forward: 1.0, ..Default::default() };
    for _ in 0..10 {
        world.advance(command, false, tic);
    }
    let at_tic = world.view_pose(1.0).0;
    world.advance(command, false, tic / 2.0);
    let halfway = world.view_pose(1.0).0;
    world.advance(command, false, tic / 2.0);
    let next_tic = world.view_pose(1.0).0;
    let mid =
        point((at_tic.x + next_tic.x) / 2.0, (at_tic.y + next_tic.y) / 2.0);
    assert_ne!(at_tic, next_tic);
    assert!((halfway.x - mid.x).abs() < 1e-6, "{halfway:?} {mid:?}");
    assert!((halfway.y - mid.y).abs() < 1e-6, "{halfway:?} {mid:?}");
}

/// An empty hall, long enough to run east for several seconds.
fn hall() -> World {
    let (west, east, side) = (-8000., 8000., 256.);
    let lines = [
        (point(west, -side), point(east, -side), Some(0), None, 0),
        (point(east, -side), point(east, side), Some(0), None, 0),
        (point(east, side), point(west, side), Some(0), None, 0),
        (point(west, side), point(west, -side), Some(0), None, 0),
    ];
    let level =
        RuntimeLevel::test_level(&[(0., 128.)], &lines, point(-7800., 0.));
    let body = PlayerBody::spawn(&level).unwrap();
    World::new(level, body)
}

/// Frame times to draw with: steady rates above, at and below the tic
/// rate, and loaded machines whose frames vary or stall for up to a quarter
/// of a second, or longer.
pub(crate) fn frame_patterns() -> Vec<(&'static str, Vec<f64>)> {
    let mut seed = 0x2545_f491_u32;
    let mut random = move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(seed >> 8) / f64::from(1_u32 << 24)
    };
    let steady = |hz: f64| vec![1.0 / hz; 3 * hz as usize];
    vec![
        ("240 Hz", steady(240.)),
        ("144 Hz", steady(144.)),
        ("60 Hz", steady(60.)),
        ("50 Hz", steady(50.)),
        ("35 Hz", steady(35.)),
        ("24 Hz", steady(24.)),
        ("10 Hz", steady(10.)),
        ("jitter", (0..300).map(|_| 0.002 + 0.04 * random()).collect()),
        (
            "stalls",
            (0..200)
                .map(|frame| {
                    if frame % 9 == 8 {
                        0.1 + 0.15 * random()
                    } else {
                        1. / 60. + 0.004 * random()
                    }
                })
                .collect(),
        ),
        ("frozen", [1. / 60.; 20].into_iter().chain([1.5]).collect()),
    ]
}

/// The time a frame of `elapsed` seconds gives the world: long frames are
/// cut short.
fn counted(elapsed: f64) -> f64 {
    elapsed.min(0.25)
}

/// At a steady speed, the drawn view must move in step with the time each
/// frame took, whatever the frame rate or load: no frame may stand still,
/// jump ahead or step back.
#[test]
fn the_view_moves_smoothly_at_any_frame_rate_and_load() {
    let tic = SimulationRate::DEFAULT.step_seconds();
    let run = PlayerCommand {
        input: TicInput { forward: true, run: true, ..TicInput::default() },
        ..Default::default()
    };
    for (name, frames) in frame_patterns() {
        let mut world = hall();
        let mut last = world.body().position();
        let mut tic_distance = 0.0;
        for _ in 0..105 {
            world.advance(run, false, tic);
            tic_distance = world.body().position().x - last.x;
            last = world.body().position();
        }
        let speed = tic_distance / tic;
        assert!(speed > 400., "{name}: {speed}");
        let mut drawn = world.view_pose(1.0).0;
        for (frame, &elapsed) in frames.iter().enumerate() {
            world.advance(run, false, elapsed);
            let now = world.view_pose(1.0).0;
            let expected = speed * counted(elapsed);
            let moved = now.x - drawn.x;
            assert!(
                (moved - expected).abs() <= 0.01 * expected,
                "{name} frame {frame} of {elapsed} s: moved {moved}, expected {expected}"
            );
            assert!(now.y.abs() < 1e-9, "{name} frame {frame}: {now:?}");
            drawn = now;
        }
    }
}

/// A held turn key must turn the drawn view in step with the time each
/// frame took, whatever the frame rate or load.
#[test]
fn the_view_turns_smoothly_at_any_frame_rate_and_load() {
    let tic = SimulationRate::DEFAULT.step_seconds();
    let turn = PlayerCommand {
        input: TicInput { turn_left: true, ..TicInput::default() },
        ..Default::default()
    };
    let turned = |from: f64, to: f64| (to - from + PI).rem_euclid(TAU) - PI;
    for (name, frames) in frame_patterns() {
        let mut world = hall();
        let mut last = world.body().yaw_radians();
        let mut tic_turn = 0.0;
        for _ in 0..35 {
            world.advance(turn, false, tic);
            tic_turn = turned(last, world.body().yaw_radians());
            last = world.body().yaw_radians();
        }
        let rate = tic_turn / tic;
        assert!(rate > 1., "{name}: {rate}");
        let mut drawn = world.view_pose(1.0).2;
        for (frame, &elapsed) in frames.iter().enumerate() {
            world.advance(turn, false, elapsed);
            let now = world.view_pose(1.0).2;
            let expected = rate * counted(elapsed);
            let moved = turned(drawn, now);
            assert!(
                (moved - expected).abs() <= 0.01 * expected,
                "{name} frame {frame} of {elapsed} s: turned {moved}, expected {expected}"
            );
            drawn = now;
        }
    }
}

#[test]
fn every_tic_tells_what_the_player_did() {
    let mut world = world();
    let step = SimulationRate::DEFAULT.step_seconds();
    let command = PlayerCommand {
        yaw_delta_radians: TAU / 64.0,
        input: TicInput { forward: true, run: true, ..TicInput::default() },
        ..PlayerCommand::default()
    };
    let walk = TicCommand { forward_move: 50, ..TicCommand::default() };
    world.body_mut().hold_attack(true);
    // The mouse turns once a frame, however many tics that takes.
    world.advance(command, true, 2.0 * step);
    assert_eq!(
        world.tic_commands(),
        [
            TicCommand { turn: 1024, attack: true, use_action: true, ..walk },
            TicCommand { attack: true, ..walk },
        ]
    );
    world.set_paused(true);
    assert!(world.tic_commands().is_empty());
    world.set_paused(false);
    world.advance(command, false, 0.0);
    assert!(world.tic_commands().is_empty());
    world.body_mut().hold_attack(false);
    let both = TicCommand { turn: 2048, ..walk };
    world.advance(command, false, step);
    assert_eq!(world.tic_commands(), [both]);
}

#[test]
fn the_speed_is_that_of_the_last_tic() {
    let mut world = world();
    let step = SimulationRate::DEFAULT.step_seconds();
    let command = PlayerCommand { forward: 1.0, ..PlayerCommand::default() };
    for _ in 0..3 {
        let from = world.body().position().x;
        world.advance(command, false, step);
        let moved = world.body().position().x - from;
        assert!((world.body().speed() - moved * 35.0).abs() < 1e-9);
        assert!(moved > 0.0);
    }
}
