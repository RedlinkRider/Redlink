use super::World;
use crate::{
    BeholdPower, ExitKind, MapPoint, PlayerBody, PlayerCommand, RuntimeLevel,
    SimulationRate,
};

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
fn a_paused_world_stands_still() {
    let step = SimulationRate::DEFAULT.step_seconds();
    let mut world = world();
    world.advance(command(0), false, step);
    world.set_paused(true);
    let before = state(&world);
    for tic in 0..35 {
        assert_eq!(
            world.advance(command(tic), true, step),
            crate::PlayerStepOutcome::default()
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
