use super::*;
use crate::level::MoveDirection;
use redlink_definitions::actors::ActorFlags;

const ZOMBIEMAN: u16 = 3004;
const IMP: u16 = 3001;
const DEMON: u16 = 3002;
const ARCHVILE: u16 = 64;
const PAIN_ELEMENTAL: u16 = 71;
const PLAYER: MapPoint = MapPoint { x: -400., y: 0. };

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

fn player() -> SightBody {
    SightBody { position: PLAYER, feet_z: 0., height: 56. }
}

/// An open room 1024 units wide.
fn room() -> RuntimeLevel {
    let (a, b) = (point(-512., -512.), point(512., -512.));
    let (c, d) = (point(512., 512.), point(-512., 512.));
    let walls = [(a, b), (b, c), (c, d), (d, a)]
        .map(|(start, end)| (start, end, Some(0), None, 0));
    RuntimeLevel::test_level(&[(0., 128.)], &walls, PLAYER)
}

fn add(
    level: &mut RuntimeLevel,
    at: MapPoint,
    kind: u16,
    friend: bool,
) -> ActorId {
    let id = level.add_test_monster(at, kind);
    level.actor_mut(id).unwrap().flags.friend = friend;
    id
}

/// Runs the level for `tics`, and counts the hits on the player.
fn run(level: &mut RuntimeLevel, tics: u32) -> usize {
    let mut hits = 0;
    for _ in 0..tics {
        level.step_actors(Some(player()));
        hits += level.take_player_hits().len();
    }
    hits
}

#[test]
fn friends_kill_monsters_and_never_hurt_the_player() {
    for kind in [IMP, DEMON] {
        let mut level = room();
        let friend = add(&mut level, point(-200., 0.), kind, true);
        level.actor_mut(friend).unwrap().health = 5000;
        let enemy = add(&mut level, point(200., 0.), ZOMBIEMAN, false);
        level.actor_mut(enemy).unwrap().angle_degrees = 0;
        level.step_actors(None);
        let fights = Some(ActorTarget::Actor(enemy));
        let mut fought = false;
        for _ in 0..2000 {
            // The player is out of the zombieman's reach here.
            level.step_actors(None);
            fought |= level.actor(friend).unwrap().target == fights;
        }
        assert!(fought);
        assert!(level.actor(enemy).is_none_or(|enemy| !enemy.is_alive()));
        assert_eq!(run(&mut level, 700), 0);
    }
}

#[test]
fn a_friend_without_enemies_stays_with_the_player() {
    let mut level = room();
    let friend = add(&mut level, point(400., 300.), DEMON, true);
    assert_eq!(run(&mut level, 700), 0);
    let actor = level.actor(friend).unwrap();
    assert_eq!(actor.target, Some(ActorTarget::Player));
    let away = (actor.position().x - PLAYER.x).hypot(actor.position().y);
    assert!(away < 400., "{away}");
}

#[test]
fn monsters_fight_friends_they_see() {
    let mut level = room();
    let friend = add(&mut level, point(200., 0.), IMP, true);
    let enemy = add(&mut level, point(0., 0.), IMP, false);
    level.step_actors(None);
    assert!(level.look_for_target(enemy, None, true));
    let target = level.actor(enemy).unwrap().target;
    assert_eq!(target, Some(ActorTarget::Actor(friend)));
    // Without friends there is nobody to look for.
    level.actor_mut(friend).unwrap().flags.friend = false;
    level.step_actors(None);
    assert!(!level.look_for_target(enemy, None, true));
}

#[test]
fn friends_forgive_the_player_and_each_other() {
    let mut level = room();
    let friend = add(&mut level, point(0., 0.), IMP, true);
    let other = add(&mut level, point(100., 0.), IMP, true);
    level.damage_actor(friend, 5, Some(player()));
    level.damage_by_actor(friend, 5, other, None);
    assert_eq!(level.actor(friend).unwrap().target, None);
    let enemy = add(&mut level, point(200., 0.), IMP, false);
    level.damage_by_actor(friend, 5, enemy, None);
    let target = level.actor(friend).unwrap().target;
    assert_eq!(target, Some(ActorTarget::Actor(enemy)));
}

#[test]
fn a_friend_holds_its_fire_with_the_player_in_the_way() {
    let mut level = room();
    let friend = add(&mut level, point(-500., 0.), IMP, true);
    let enemy = add(&mut level, point(0., 0.), IMP, false);
    let actor = level.actor_mut(friend).unwrap();
    actor.target = Some(ActorTarget::Actor(enemy));
    let target = level.actor(enemy).unwrap().sight_body();
    assert!(level.friend_in_the_way(friend, target, Some(player())));
    assert!(!level.friend_in_the_way(friend, target, None));
    add(&mut level, point(-200., 0.), IMP, true);
    assert!(level.friend_in_the_way(friend, target, None));
    // Its enemies do not care.
    level.actor_mut(friend).unwrap().flags.friend = false;
    assert!(!level.friend_in_the_way(friend, target, Some(player())));
}

#[test]
fn maps_and_patches_make_friends_who_do_not_count_as_kills() {
    let mut level = room();
    let zombie = level.definitions().map_actor(ZOMBIEMAN).unwrap();
    let thing = level.add_test_thing(point(0., 0.), 0., ZOMBIEMAN, 0);
    let mut thing = *level.thing(thing).unwrap();
    for (flags, friend) in [(0x07, false), (0x87, true)] {
        thing.flags = flags;
        let id = level.spawn_map_monster(&thing, zombie).unwrap();
        assert_eq!(level.is_friend(id), friend);
        level.damage_actor(id, 1000, None);
    }
    assert_eq!(level.kill_totals(), (1, 1));
    let patched = ActorFlags::default().with_bits(0x4000_0000);
    assert!(patched.friend);
}

#[test]
fn the_player_aims_at_a_friend_only_when_there_is_nobody_else() {
    let mut level = room();
    let friend = add(&mut level, point(-200., 0.), IMP, true);
    level.step_actors(None);
    let start = ActorTracePoint { position: PLAYER, z: 36. };
    level.set_actor_pose(friend, point(-200., 0.), 40.);
    let at_friend = level.autoaim(start, 0.).unwrap().slope;
    assert!(at_friend > 0.);
    let enemy = add(&mut level, point(200., 0.), IMP, false);
    level.set_actor_pose(enemy, point(200., 0.), 0.);
    let at_enemy = level.autoaim(start, 0.).unwrap().slope;
    assert!(at_enemy < at_friend, "{at_enemy} {at_friend}");
}

#[test]
fn what_a_friend_spits_and_what_it_raises_are_friends() {
    for friend in [false, true] {
        let mut level = room();
        let spitter = add(&mut level, point(0., 0.), PAIN_ELEMENTAL, friend);
        level.actor_mut(spitter).unwrap().target = Some(ActorTarget::Player);
        level.pain_attack(spitter, Some(player()));
        let soul = level.actors().find(|it| it.id() != spitter).unwrap();
        assert_eq!(soul.flags().friend, friend);

        let mut level = room();
        let corpse = add(&mut level, point(0., 0.), ZOMBIEMAN, !friend);
        level.damage_actor(corpse, 20, None);
        for _ in 0..100 {
            level.step_actors(None);
        }
        let vile = add(&mut level, point(50., 0.), ARCHVILE, friend);
        level.actor_mut(vile).unwrap().move_direction =
            Some(MoveDirection::West);
        level.vile_chase(vile, None);
        let risen = level.actor(corpse).unwrap();
        assert!(risen.is_alive());
        assert_eq!(risen.flags().friend, friend);
    }
}
