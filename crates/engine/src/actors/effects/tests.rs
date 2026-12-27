use super::super::attack::ShotPath;
use crate::level::{ActorId, MapPoint, RuntimeActor, RuntimeLevel, SightBody};
use redlink_definitions::actors::ActorClass;

const ZOMBIEMAN: u16 = 3004;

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

fn effects(level: &RuntimeLevel, class: ActorClass) -> Vec<&RuntimeActor> {
    level
        .actors()
        .filter(|actor| {
            actor.state().is_some_and(|state| state.definition().class == class)
        })
        .collect()
}

/// The player's bullets start 8 units above the player's middle.
const SHOT_Z: f64 = 36.0;

#[test]
fn player_bullets_leave_a_puff_4_units_before_the_wall() {
    let (mut level, _) = room(point(-300., 0.), true);
    level.fire_player_bullets(player(), (0., 0.0), 1, true);
    let puffs = effects(&level, ActorClass::BulletPuff);
    let [puff] = puffs.as_slice() else { panic!("one puff: {puffs:?}") };
    assert!((puff.position().x - 124.).abs() < 1e-9);
    assert!((puff.feet_z() - SHOT_Z).abs() <= 4.);
    let state = puff.state().unwrap();
    assert_eq!(state.sprite_frame(), Some(("PUFF", 'A')));
    assert!((1..=4).contains(&state.tics()));
    assert!(effects(&level, ActorClass::Blood).is_empty());
}

#[test]
fn player_bullets_bleed_the_monster_they_hit_by_damage() {
    for _ in 0..8 {
        let (mut level, id) = room(point(300., 0.), false);
        level.fire_player_bullets(player(), (0., 0.0), 1, true);
        let damage = 20 - level.actor(id).unwrap().health();
        let blood = effects(&level, ActorClass::Blood);
        let [blood] = blood.as_slice() else { panic!("one blood: {blood:?}") };
        assert!((blood.position().x - 270.).abs() < 1.);
        let frame = match damage {
            5 => 'A',
            10 => 'B',
            _ => 'C',
        };
        assert_eq!(
            blood.state().unwrap().sprite_frame(),
            Some(("BLUD", frame))
        );
        assert!(effects(&level, ActorClass::BulletPuff).is_empty());
    }
}

#[test]
fn puffs_rise_and_blood_falls_to_the_floor() {
    let (mut level, _) = room(point(-300., 0.), false);
    level.spawn_effect(ActorClass::BulletPuff, point(0., 100.), 40., None, 1.);
    level.spawn_effect(ActorClass::Blood, point(0., -100.), 10., None, 2.);
    let heights = |level: &RuntimeLevel| {
        [ActorClass::BulletPuff, ActorClass::Blood]
            .map(|class| effects(level, class).first().unwrap().feet_z())
    };
    let [puff, blood] = heights(&level);
    let mut blood_heights = Vec::new();
    for _ in 0..3 {
        level.step_actors(None);
        blood_heights.push(heights(&level)[1] - blood);
    }
    assert!((heights(&level)[0] - puff - 3.).abs() < 1e-9);
    assert_eq!(blood_heights, [2., 3., 3.]);
    for _ in 0..12 {
        level.step_actors(None);
    }
    let blood = effects(&level, ActorClass::Blood);
    assert_eq!(blood.first().unwrap().feet_z(), 0.);
    assert!(blood.first().unwrap().grounded());
}

#[test]
fn monster_bullets_bleed_the_player_or_puff_on_a_wall() {
    let (mut level, id) = room(point(300., 0.), false);
    assert!(level.look_for_player(id, Some(player()), true));
    let mut hits = 0;
    for _ in 0..20 {
        level.pos_attack(id, Some(player()), "DSPISTOL");
        hits += level.take_player_damage().len();
    }
    let blood = effects(&level, ActorClass::Blood);
    assert!(hits > 0);
    assert_eq!(blood.len(), hits);
    // 10 units before the player's 16-unit square, toward the zombieman.
    assert!(blood.iter().all(|blood| {
        let at = blood.position();
        at.x > 0. && (16.0..=26.0).contains(&at.x.max(at.y.abs()))
    }));
    assert_eq!(effects(&level, ActorClass::BulletPuff).len(), 20 - hits);
}

/// A room whose floor steps up 24 units at `x = 10`.
fn stepped_room() -> RuntimeLevel {
    let lines = [
        (point(-512., -512.), point(512., -512.), Some(0), None, 0),
        (point(512., -512.), point(512., 512.), Some(0), None, 0),
        (point(512., 512.), point(-512., 512.), Some(0), None, 0),
        (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
        (point(10., -512.), point(10., 512.), Some(0), Some(1), 0),
    ];
    RuntimeLevel::test_level(
        &[(0., 256.), (24., 256.)],
        &lines,
        point(-300., 0.),
    )
}

#[test]
fn a_puff_on_a_step_s_lower_texture_stays_where_it_hit() {
    // The step's higher floor lies within the puff's radius, but not
    // under its centre.
    let mut level = stepped_room();
    level.spawn_rising(ActorClass::BulletPuff, point(6., 0.), 8., None, 1., 0);
    level.step_actors(None);
    let puffs = effects(&level, ActorClass::BulletPuff);
    assert_eq!(puffs.first().unwrap().feet_z(), 9.);
}

#[test]
fn a_wall_puff_keeps_the_floor_of_the_sector_its_shot_came_through() {
    let shot =
        |x| crate::level::ActorTracePoint { position: point(x, 0.), z: 8. };
    let mut level = stepped_room();
    let wall = level
        .bullet_wall_hit(ShotPath { start: shot(0.), end: shot(100.) })
        .unwrap();
    assert_eq!(wall.sector, level.sector_id(0));

    // Lookups in a test level always find sector 0, so raise its floor and
    // let the shot come through the lower sector 1, as a lookup finds the
    // far side of a wall that a shot grazes.
    for (index, floor_height) in [(0, 24.), (1, 0.)] {
        let sector = level.sector_id(index).unwrap();
        level.sector_mut(sector).unwrap().floor_height = floor_height;
    }
    let wall = super::WallHit { sector: level.sector_id(1), ..wall };
    level.spawn_wall_puff(
        ShotPath { start: shot(0.), end: shot(100.) },
        wall,
        None,
    );
    level.step_actors(None);
    let puffs = effects(&level, ActorClass::BulletPuff);
    assert!((puffs.first().unwrap().feet_z() - 9.).abs() <= 4.);
}

#[test]
fn a_shot_into_the_floor_puffs_there_unless_shots_pass_through_planes() {
    // From 36 units up, a slope of -1/2 meets the floor 72 units ahead,
    // well before the wall at x = 128.
    for (through, x) in [(false, 68.), (true, 124.)] {
        let (mut level, _) = room(point(-300., 0.), true);
        let mut flags = level.profile().flags;
        flags.shots_pass_through_planes = through;
        level.set_compatibility_flags(flags);
        level.fire_player_bullets(player(), (0., -0.5), 1, true);
        let puffs = effects(&level, ActorClass::BulletPuff);
        let [puff] = puffs.as_slice() else { panic!("one puff: {puffs:?}") };
        assert!((puff.position().x - x).abs() < 1e-9, "{through}");
    }
}

#[test]
fn a_shot_up_into_the_ceiling_stops_there() {
    let (level, _) = room(point(-300., 0.), true);
    let start =
        crate::level::ActorTracePoint { position: point(0., 0.), z: 36. };
    // The ceiling at 256 is 220 units up: 110 units ahead at slope 2.
    let end =
        crate::level::ActorTracePoint { position: point(1000., 0.), z: 2036. };
    let hit = level.bullet_wall_hit(ShotPath { start, end }).unwrap();
    assert_eq!(
        hit.stop,
        super::super::attack::ShotStop::Ceiling { sky: false }
    );
    assert!((hit.fraction * 1000. - 110.).abs() < 1e-9);
}
