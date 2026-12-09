use crate::level::runtime::{ActorId, MapPoint, RuntimeLevel, SightBody};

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

fn health_lost(level: &RuntimeLevel, id: ActorId) -> u16 {
    20 - level.actor(id).unwrap().health()
}

#[test]
fn a_pistol_bullet_deals_5_10_or_15_damage() {
    let (mut level, id) = room(point(300., 0.), false);
    level.fire_player_bullets(player(), 0., 1, true);
    assert!([5, 10, 15].contains(&health_lost(&level, id)));
}

#[test]
fn walls_stop_the_players_bullets() {
    let (mut level, id) = room(point(300., 0.), true);
    level.fire_player_bullets(player(), 0., 1, true);
    assert_eq!(health_lost(&level, id), 0);
}

#[test]
fn autoaim_raises_the_shot_to_a_monster_above_the_player() {
    let (mut level, id) = room(point(300., 0.), false);
    assert!(level.set_actor_pose(id, point(300., 0.), 100.));
    level.fire_player_bullets(player(), 0., 1, true);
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
            crate::player::ActorTracePoint { position: point(0., 0.), z: 36. };
        assert!(level.bullet_slope(start, 0.) > 0.0);
    }
}

#[test]
fn autoaim_is_level_without_a_monster_in_reach() {
    let (level, _) = room(point(-300., 0.), false);
    let start =
        crate::player::ActorTracePoint { position: point(0., 0.), z: 36. };
    assert_eq!(level.bullet_slope(start, 0.), 0.0);
}

#[test]
fn bullets_queue_the_special_lines_they_reach_for_gun_activation() {
    let (mut level, _) = room(point(300., 0.), true);
    level.set_test_line_special(WALL, SHOOT_OPEN_DOOR);
    level.fire_player_bullets(player(), 0., 1, true);
    assert_eq!(level.take_shot_lines(), [WALL]);
    level.fire_player_bullets(player(), 180., 1, true);
    assert!(level.take_shot_lines().is_empty());
}

#[test]
fn a_close_shotgun_blast_lands_all_seven_pellets() {
    let (mut level, id) = room(point(40., 0.), false);
    level.actors.get_mut(id).unwrap().health = 1000;
    level.fire_player_bullets(player(), 0., 7, false);
    let lost = 1000 - level.actor(id).unwrap().health();
    assert!((35..=105).contains(&lost) && lost % 5 == 0, "{lost}");
}
