use crate::level::{ActorId, LineCrossing, MapPoint, RuntimeLevel, SightBody};
use redlink_definitions::GameDefinitions;
use redlink_definitions::actors::{ActorClass, WeaponType};

const ZOMBIEMAN: u16 = 3004;
const WALL: usize = 4;
const SHOOT_OPEN_DOOR: i32 = 46;

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

/// A tall open room with a zombieman at `monster` and, when `wall` is set,
/// a one-sided line across `x = 128`. The player stands at the origin.
fn room(monster: MapPoint, wall: bool) -> (RuntimeLevel, ActorId) {
    let mut lines = vec![
        (point(-512., -512.), point(512., -512.), Some(0), None, 0),
        (point(512., -512.), point(512., 512.), Some(0), None, 0),
        (point(512., 512.), point(-512., 512.), Some(0), None, 0),
        (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
    ];
    if wall {
        lines.push((point(128., -64.), point(128., 64.), Some(0), None, 0));
    }
    let mut level =
        RuntimeLevel::test_level(&[(0., 256.)], &lines, point(0., 0.));
    let id = level.add_test_monster(monster, ZOMBIEMAN);
    (level, id)
}

fn player() -> SightBody {
    SightBody { position: point(0., 0.), feet_z: 0., height: 56. }
}

fn health_lost(level: &RuntimeLevel, id: ActorId) -> i32 {
    20 - level.actor(id).unwrap().health()
}

#[test]
fn a_pistol_bullet_deals_5_10_or_15_damage() {
    let (mut level, id) = room(point(300., 0.), false);
    level.fire_player_bullets(player(), (0., 0.0), 1, true);
    assert!([5, 10, 15].contains(&health_lost(&level, id)));
}

#[test]
fn walls_stop_the_players_bullets() {
    let (mut level, id) = room(point(300., 0.), true);
    level.fire_player_bullets(player(), (0., 0.0), 1, true);
    assert_eq!(health_lost(&level, id), 0);
}

/// A fence whose lines have another, higher sector on both sides than the room
/// it stands in, as maps do for bridges.
#[test]
fn bullets_pass_a_fence_of_a_sector_that_is_not_there() {
    let wall = |from, to| (from, to, Some(0), None, 0);
    let two_sided = crate::level::TWO_SIDED;
    let lines = [
        wall(point(-512., -512.), point(512., -512.)),
        wall(point(512., -512.), point(512., 512.)),
        wall(point(512., 512.), point(-512., 512.)),
        wall(point(-512., 512.), point(-512., -512.)),
        (point(128., -64.), point(128., 64.), Some(1), Some(1), two_sided),
    ];
    // The bullet passes the first floor below it and the second above it.
    for (floor, slope, passes_planes) in
        [(50., 0., false), (50., 0., true), (25., -0.05, false)]
    {
        let bounds = [(0., 256.), (floor, 256.)];
        let mut level =
            RuntimeLevel::test_level(&bounds, &lines, point(0., 0.));
        let id = level.add_test_monster(point(300., 0.), ZOMBIEMAN);
        let mut flags = level.profile().flags;
        flags.shots_pass_through_planes = passes_planes;
        level.set_compatibility_flags(flags);
        level.fire_player_bullets(player(), (0., slope), 1, true);
        assert!(health_lost(&level, id) > 0);
    }
}

#[test]
fn a_wall_in_front_of_the_thing_diagonal_stops_hitscan_and_autoaim() {
    let start =
        crate::level::ActorTracePoint { position: point(0., 0.), z: 36. };
    for diagonal in [false, true] {
        let (mut level, id) = room(point(144., 0.), true);
        let mut flags = level.profile().flags;
        flags.hitscan_thing_diagonal = diagonal;
        level.set_compatibility_flags(flags);
        assert_eq!(level.autoaim(start, 0.).is_none(), diagonal);
        level.fire_player_bullets(player(), (0., 0.0), 1, true);
        assert_eq!(health_lost(&level, id) == 0, diagonal);
    }
}

#[test]
fn autoaim_raises_the_shot_to_a_monster_above_the_player() {
    let (mut level, id) = room(point(300., 0.), false);
    assert!(level.set_actor_pose(id, point(300., 0.), 100.));
    level.fire_player_bullets(player(), (0., 0.0), 1, true);
    assert!(health_lost(&level, id) > 0);
}

#[test]
fn autoaim_tries_slightly_to_either_side() {
    // Outside the zombieman's 20-unit radius straight ahead, but within it
    // after a 5.625 degree turn.
    for y in [30., -30.] {
        let (mut level, id) = room(point(300., y), false);
        assert!(level.set_actor_pose(id, point(300., y), 100.));
        let start =
            crate::level::ActorTracePoint { position: point(0., 0.), z: 36. };
        // Autoaim wins over a view looking down.
        assert!(level.bullet_slope(start, 0., -0.5) > 0.0);
    }
}

#[test]
fn shots_follow_the_view_without_a_monster_in_reach() {
    let (level, _) = room(point(-300., 0.), false);
    let start =
        crate::level::ActorTracePoint { position: point(0., 0.), z: 36. };
    assert_eq!(level.bullet_slope(start, 0., 0.0), 0.0);
    assert_eq!(level.bullet_slope(start, 0., 0.25), 0.25);
}

#[test]
fn bullets_queue_the_special_lines_they_reach_for_gun_activation() {
    let (mut level, _) = room(point(300., 0.), true);
    level.set_test_line_special(WALL, SHOOT_OPEN_DOOR);
    level.fire_player_bullets(player(), (0., 0.0), 1, true);
    // The wall faces away from the player.
    let hit = LineCrossing { line: WALL, from_front: false };
    assert_eq!(level.take_shot_lines(), [hit]);
    level.fire_player_bullets(player(), (180., 0.0), 1, true);
    assert!(level.take_shot_lines().is_empty());
}

#[test]
fn a_close_shotgun_blast_lands_all_seven_pellets() {
    let (mut level, id) = room(point(40., 0.), false);
    level.actor_mut(id).unwrap().health = 1000;
    level.fire_player_bullets(player(), (0., 0.0), 7, false);
    let lost = 1000 - level.actor(id).unwrap().health();
    assert!((35..=105).contains(&lost) && lost % 5 == 0, "{lost}");
}

fn first_of(level: &RuntimeLevel, class: ActorClass) -> Option<ActorId> {
    level
        .actors()
        .find(|actor| actor.state().map(|state| state.class()) == Some(class))
        .map(|actor| actor.id())
}

fn run(level: &mut RuntimeLevel, player: SightBody, tics: u32) {
    for _ in 0..tics {
        level.step_actors(Some(player));
    }
}

#[test]
fn a_player_rocket_passes_its_shooter_and_kills_a_zombieman() {
    let (mut level, id) = room(point(300., 0.), false);
    assert!(
        level
            .fire_player_missile(player(), (0., 0.0), ActorClass::Rocket)
            .is_some()
    );
    run(&mut level, player(), 20);
    assert!(!level.actor(id).unwrap().is_alive());
    assert!(level.take_player_damage().is_empty());
}

#[test]
fn a_rocket_fired_into_a_near_wall_hurts_the_player() {
    let (mut level, _) = room(point(-300., 0.), true);
    let player = SightBody { position: point(100., 0.), ..player() };
    level.fire_player_missile(player, (0., 0.0), ActorClass::Rocket);
    run(&mut level, player, 3);
    assert!(!level.take_player_damage().is_empty());
}

#[test]
fn player_missiles_autoaim_up_at_a_monster() {
    let (mut level, id) = room(point(300., 0.), false);
    assert!(level.set_actor_pose(id, point(300., 0.), 100.));
    let ball = level
        .fire_player_missile(player(), (0., 0.0), ActorClass::PlasmaBall)
        .unwrap();
    assert!(level.actor(ball).unwrap().momentum[2] > 0.0);
}

#[test]
fn the_bfg_spray_hurts_monsters_ahead_of_the_player_with_bursts() {
    let (mut level, id) = room(point(300., 150.), false);
    level.actor_mut(id).unwrap().health = 1000;
    level.fire_player_missile(player(), (0., 0.0), ActorClass::BfgBall);
    run(&mut level, player(), 50);
    let lost = 1000 - level.actor(id).unwrap().health();
    assert!(lost >= 15, "{lost}");
    assert!(first_of(&level, ActorClass::BfgExtra).is_some());
}

#[test]
fn the_bfg_spray_misses_monsters_behind_the_ball() {
    let (mut level, id) = room(point(300., 150.), false);
    level.fire_player_missile(player(), (180., 0.0), ActorClass::BfgBall);
    run(&mut level, player(), 50);
    assert_eq!(health_lost(&level, id), 0);
}

#[test]
fn a_close_super_shotgun_blast_lands_all_twenty_pellets() {
    let (mut level, id) = room(point(40., 0.), false);
    level.actor_mut(id).unwrap().health = 1000;
    level.fire_super_shotgun(player(), (0., 0.0));
    let lost = 1000 - level.actor(id).unwrap().health();
    assert!((100..=300).contains(&lost) && lost % 5 == 0, "{lost}");
}

#[test]
fn the_chainsaw_cuts_only_within_65_units_and_pulls_toward_its_victim() {
    let (mut level, id) = room(point(60., 2.), false);
    let facing = level.player_saw(player(), 0.);
    let lost = health_lost(&level, id);
    assert!((2..=20).contains(&lost) && lost % 2 == 0, "{lost}");
    assert_eq!(facing, Some(4.5));
    let (mut level, id) = room(point(100., 0.), false);
    assert_eq!(level.player_saw(player(), 0.), None);
    assert_eq!(health_lost(&level, id), 0);
}

#[test]
fn nothing_is_pushed_while_the_player_holds_the_chainsaw() {
    let flags = |weapon| GameDefinitions::builtin().weapon(weapon).flags;
    let (mut level, id) = room(point(60., 0.), false);
    level.actor_mut(id).unwrap().health = 1000;
    level.set_player_weapon(flags(WeaponType::Chainsaw));
    level.player_saw(player(), 0.);
    // Whatever hits it, such as a rocket fired before.
    level.damage_actor(id, 20, Some(player()));
    assert_eq!(level.actor(id).unwrap().momentum, [0.0; 3]);
    level.set_player_weapon(flags(WeaponType::Fist));
    level.player_punch(player(), 0., false);
    assert_ne!(level.actor(id).unwrap().momentum, [0.0; 3]);
}

#[test]
fn the_chainsaw_turns_a_small_step_or_settles_just_short() {
    let near = |angle: f64, expected: f64| (angle - expected).abs() < 1e-9;
    assert!(near(super::saw_turn(0., 30.), 30. - 90. / 21.));
    assert!(near(super::saw_turn(0., 2.), 4.5));
    assert!(near(super::saw_turn(0., 330.), 330. + 90. / 21.));
    assert!(near(super::saw_turn(0., 358.), 355.5));
}

#[test]
fn a_punch_reaches_64_units_and_turns_the_player_to_face_its_victim() {
    let (mut level, id) = room(point(60., 10.), false);
    let facing = level.player_punch(player(), 0., false);
    let lost = health_lost(&level, id);
    assert!((2..=20).contains(&lost) && lost % 2 == 0, "{lost}");
    assert_eq!(facing, Some(10_f64.atan2(60.).to_degrees()));
    let (mut level, id) = room(point(100., 0.), false);
    assert_eq!(level.player_punch(player(), 0., false), None);
    assert_eq!(health_lost(&level, id), 0);
}

#[test]
fn berserk_makes_a_punch_ten_times_as_hard() {
    let (mut level, id) = room(point(60., 0.), false);
    level.actor_mut(id).unwrap().health = 1000;
    level.player_punch(player(), 0., true);
    let lost = 1000 - level.actor(id).unwrap().health();
    assert!((20..=200).contains(&lost) && lost % 20 == 0, "{lost}");
}

#[test]
fn an_impassable_two_sided_fence_allows_autoaim_and_bullets() {
    // PTR_AimTraverse and PTR_ShootTraverse use the opening, ignoring
    // the movement blocking flag and the middle texture.
    const FENCE: u32 = 0x0001 | 0x0004;
    for (floor, ceiling, open) in [(0., 128., true), (64., 64., false)] {
        let lines =
            [(point(128., -64.), point(128., 64.), Some(0), Some(1), FENCE)];
        let mut level = RuntimeLevel::test_level(
            &[(0., 128.), (floor, ceiling)],
            &lines,
            point(0., 0.),
        );
        let id = level.add_test_monster(point(300., 0.), ZOMBIEMAN);
        let start =
            crate::level::ActorTracePoint { position: point(0., 0.), z: 36. };
        assert_eq!(level.autoaim(start, 0.).is_some(), open);
        level.fire_player_bullets(player(), (0., 0.), 1, true);
        assert_eq!(health_lost(&level, id) > 0, open);
    }
}
