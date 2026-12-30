use super::Blast;
use crate::level::{
    ActorId, ActorState, ActorTarget, MapPoint, RuntimeLevel, SightBody,
};
use redlink_definitions::GameDefinitions;
use redlink_definitions::actors::{ActorClass, StateLabel};

const CYBERDEMON: u16 = 16;
const IMP: u16 = 3001;

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

fn player_at(x: f64, y: f64) -> SightBody {
    SightBody { position: point(x, y), feet_z: 0., height: 56. }
}

/// An open room with a cyberdemon at the origin that targets the player.
fn room() -> (RuntimeLevel, ActorId) {
    let lines = [
        (point(-512., -512.), point(512., -512.), Some(0), None, 0),
        (point(512., -512.), point(512., 512.), Some(0), None, 0),
        (point(512., 512.), point(-512., 512.), Some(0), None, 0),
        (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
    ];
    let mut level =
        RuntimeLevel::test_level(&[(0., 256.)], &lines, point(-400., 0.));
    let id = level.add_test_monster(point(0., 0.), CYBERDEMON);
    level.actor_mut(id).unwrap().target = Some(ActorTarget::Player);
    (level, id)
}

fn rocket(level: &RuntimeLevel) -> Option<ActorId> {
    level
        .actors()
        .find(|actor| {
            actor.state().map(|state| state.class()) == Some(ActorClass::Rocket)
        })
        .map(|actor| actor.id())
}

/// The explosion of a barrel or a rocket.
const BARREL_BLAST: Blast = Blast { damage: 128, radius: 128 };

#[test]
fn splash_damage_falls_off_with_distance_to_the_edge() {
    let spot = point(0., 0.);
    assert_eq!(BARREL_BLAST.damage_at(spot, point(10., 0.), 20.), Some(128));
    assert_eq!(BARREL_BLAST.damage_at(spot, point(100., 60.), 20.), Some(48));
    assert_eq!(BARREL_BLAST.damage_at(spot, point(-60., 100.5), 20.), Some(48));
    assert_eq!(BARREL_BLAST.damage_at(spot, point(148., 0.), 20.), None);
}

#[test]
fn an_explosion_may_reach_farther_or_less_far_than_its_damage() {
    let blast = Blast { damage: 100, radius: 50 };
    let at = |x| blast.damage_at(point(0., 0.), point(x, 0.), 20.);
    assert_eq!((at(0.), at(45.)), (Some(101), Some(51)));
    assert_eq!((at(69.), at(70.)), (Some(3), None));
}

#[test]
fn a_cyberdemon_fires_a_rocket() {
    let (mut level, id) = room();
    assert_eq!(rocket(&level), None);
    level.missile_attack(id, Some(player_at(400., 0.)), ActorClass::Rocket);
    assert!(rocket(&level).is_some());
}

#[test]
fn explosions_hurt_bodies_in_reach_but_not_the_cyberdemon() {
    let (mut level, id) = room();
    let imp = level.add_test_monster(point(0., 70.), IMP);
    let far_imp = level.add_test_monster(point(0., -300.), IMP);
    let player = player_at(100., 0.);
    level.missile_attack(id, Some(player), ActorClass::Rocket);
    let bomb = rocket(&level).unwrap();
    let cyber_health = level.actor(id).unwrap().health();
    level.explode(bomb, Some(player));

    assert_eq!(level.actor(id).unwrap().health(), cyber_health);
    assert!(!level.actor(imp).unwrap().is_alive());
    assert_eq!(level.actor(far_imp).unwrap().health(), 60);
    let spot = level.actor(bomb).unwrap().position();
    let expected = BARREL_BLAST.damage_at(spot, player.position, 16.).unwrap();
    assert_eq!(level.take_player_damage(), [expected]);
}

const BARREL: u16 = 2035;

/// Steps until the barrels have burst and vanished, and returns the damage
/// the player took.
fn run_explosions(
    level: &mut RuntimeLevel,
    player: Option<SightBody>,
) -> Vec<u16> {
    let mut hits = Vec::new();
    for _ in 0..105 {
        level.step_actors(player);
        hits.extend(level.take_player_damage());
    }
    hits
}

fn classes(level: &RuntimeLevel) -> Vec<ActorClass> {
    level.actors().filter_map(|actor| Some(actor.state()?.class())).collect()
}

#[test]
fn a_shot_barrel_explodes_and_sets_off_the_next_one() {
    let (mut level, cyberdemon) = room();
    level.remove_actor(cyberdemon);
    let player = player_at(-50., 0.);
    let first = level.add_test_monster(point(50., 0.), BARREL);
    level.add_test_monster(point(120., 0.), BARREL);
    let imp = level.add_test_monster(point(220., 0.), IMP);
    assert_eq!(level.damage_actor(first, 10, Some(player)), Some(10));
    assert!(level.actor(first).unwrap().is_shootable());
    level.damage_actor(first, 10, Some(player));
    assert!(level.actor(first).unwrap().is_solid());

    let hits = run_explosions(&mut level, Some(player));
    assert!(!hits.is_empty());
    assert_eq!(classes(&level), [ActorClass::DoomImp]);
    // Only the second barrel reaches the imp.
    assert!(!level.actor(imp).unwrap().is_alive());
    assert_eq!(level.kill_totals().0, 1);
}

/// The target of an imp hurt by a barrel that a cyberdemon dealt `hits`.
fn target_after_blast(hits: &[u16]) -> (Option<ActorTarget>, ActorId) {
    let (mut level, cyberdemon) = room();
    let barrel = level.add_test_monster(point(0., 100.), BARREL);
    // The hits slide the barrel toward the imp before it bursts.
    let imp = level.add_test_monster(point(0., 260.), IMP);
    for &damage in hits {
        level.damage_by_actor(barrel, damage, cyberdemon, None);
    }
    let hurt = (0..35).any(|_| {
        level.step_actors(None);
        level.actor(imp).unwrap().health() < 60
    });
    assert!(hurt);
    (level.actor(imp).unwrap().target(), cyberdemon)
}

#[test]
fn a_barrel_blast_names_its_attacker_only_after_an_earlier_hit() {
    let (target, _) = target_after_blast(&[40]);
    assert_eq!(target, None);
    let (target, cyberdemon) = target_after_blast(&[10, 30]);
    assert_eq!(target, Some(ActorTarget::Actor(cyberdemon)));
}

#[test]
fn a_barrel_crushed_by_nobody_still_pushes_what_it_hurts() {
    let (mut level, cyberdemon) = room();
    level.remove_actor(cyberdemon);
    let barrel = level.add_test_monster(point(0., 0.), BARREL);
    let imp = level.add_test_monster(point(100., 0.), IMP);
    level.damage_actor(barrel, 20, None);
    run_explosions(&mut level, None);
    let imp = level.actor(imp).unwrap();
    assert!(imp.position().x > 100.);
    assert_eq!(imp.target(), None);
}

#[test]
fn bullets_leave_a_puff_on_a_barrel_instead_of_blood() {
    let (mut level, cyberdemon) = room();
    level.remove_actor(cyberdemon);
    level.add_test_monster(point(100., 0.), BARREL);
    level.fire_player_bullets(player_at(0., 0.), (0., 0.), 1, true);
    assert_eq!(
        classes(&level),
        [ActorClass::ExplosiveBarrel, ActorClass::BulletPuff]
    );
}

/// The damage that a rocket's blast does to the player and to an imp, both at
/// the same distance, by who fired it.
fn blast(factor: f64, by_player: bool) -> (u16, u16) {
    let (mut level, cyberdemon) = room();
    level.remove_actor(cyberdemon);
    let mut game = GameDefinitions::builtin().clone();
    let mut rocket = *game.actor(ActorClass::Rocket);
    rocket.self_damage = factor;
    game.replace_thing(rocket.class.thing_number().unwrap(), rocket);
    level.set_test_definitions(Box::leak(Box::new(game)));
    let imp = level.add_test_monster(point(100., 0.), IMP);
    let player = player_at(-100., 0.);
    let state = ActorState::enter(
        level.definitions(),
        ActorClass::Rocket,
        StateLabel::Spawn,
    );
    let rocket = level.add_test_monster(point(0., 0.), BARREL);
    let shooter =
        if by_player { ActorTarget::Player } else { ActorTarget::Actor(imp) };
    let body = level.actor_mut(rocket).unwrap();
    body.state = state;
    body.shooter = Some(shooter);
    level.radius_damage(rocket, 100, 128, Some(player));
    let hits: Vec<_> = level.take_player_damage();
    let lost = 60 - level.actor(imp).unwrap().health();
    (hits.iter().sum(), u16::try_from(lost).unwrap())
}

#[test]
fn a_missile_hurts_who_fired_it_by_its_own_factor() {
    let (player, imp) = blast(1., true);
    assert!(player > 1 && imp > 1);
    assert_eq!(blast(0.5, true), (player / 2, imp));
    assert_eq!(blast(0.5, false), (player, imp / 2));
    assert_eq!(blast(0., true), (0, imp));
}
