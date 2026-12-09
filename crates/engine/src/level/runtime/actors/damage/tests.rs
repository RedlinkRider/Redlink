use crate::level::runtime::{
    ActorId, ActorTarget, MapPoint, RuntimeLevel, SightBody,
};
use redlink_definitions::actors::StateLabel;

const ZOMBIEMAN: u16 = 3004;

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

fn room() -> (RuntimeLevel, ActorId) {
    let lines = [
        (point(-512., -512.), point(512., -512.), Some(0), None, 0),
        (point(512., -512.), point(512., 512.), Some(0), None, 0),
        (point(512., 512.), point(-512., 512.), Some(0), None, 0),
        (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
    ];
    let mut level =
        RuntimeLevel::test_level(&[(0., 128.)], &lines, point(-300., 0.));
    let id = level.add_test_monster(point(0., 0.), ZOMBIEMAN);
    (level, id)
}

fn player() -> SightBody {
    SightBody { position: point(-300., 0.), feet_z: 0., height: 56. }
}

fn label(level: &RuntimeLevel, id: ActorId) -> StateLabel {
    level.actor(id).unwrap().state().unwrap().label()
}

#[test]
fn the_player_hurting_an_idle_monster_wakes_it_against_the_player() {
    let (mut level, id) = room();
    assert_eq!(level.damage_actor(id, 1, Some(player())), Some(1));
    let actor = level.actor(id).unwrap();
    assert_eq!(actor.target, Some(ActorTarget::Player));
    assert!(matches!(label(&level, id), StateLabel::See | StateLabel::Pain));
}

#[test]
fn damage_without_an_attacker_targets_nobody() {
    let (mut level, id) = room();
    level.damage_actor(id, 1, None);
    assert_eq!(level.actor(id).unwrap().target, None);
}

#[test]
fn pain_follows_some_hits_by_the_pain_chance_and_marks_the_monster() {
    let (mut level, id) = room();
    let mut pains = 0;
    for _ in 0..19 {
        level.actors.get_mut(id).unwrap().state =
            super::super::ActorState::enter(
                level.actor(id).unwrap().state().unwrap().definition(),
                StateLabel::See,
                0,
            );
        level.damage_actor(id, 1, None);
        if label(&level, id) == StateLabel::Pain {
            pains += 1;
            assert!(level.actor(id).unwrap().just_hit);
        }
    }
    // A zombieman's pain chance is 200 in 256.
    assert!((10..19).contains(&pains), "{pains}");
}

#[test]
fn a_hurt_monster_fires_at_its_next_missile_check_despite_reaction_time() {
    let (mut level, id) = room();
    let actor = level.actors.get_mut(id).unwrap();
    actor.just_hit = true;
    actor.reaction_time = 8;
    assert!(level.decides_missile_attack(id, player()));
    assert!(!level.decides_missile_attack(id, player()));
}

#[test]
fn dead_monsters_take_no_more_damage() {
    let (mut level, id) = room();
    assert_eq!(level.damage_actor(id, 30, Some(player())), Some(20));
    assert_eq!(level.damage_actor(id, 5, Some(player())), Some(0));
}

#[test]
fn a_killed_monster_dies_shrinks_and_stops_blocking_when_it_falls() {
    let (mut level, id) = room();
    level.damage_actor(id, 20, Some(player()));
    let corpse = level.actor(id).unwrap();
    assert_eq!(label(&level, id), StateLabel::Death);
    assert_eq!(corpse.height(), 14.);
    assert!(corpse.is_solid());
    for _ in 0..35 {
        level.step_actors(Some(player()));
    }
    assert_eq!(label(&level, id), StateLabel::Death);
    assert!(!level.actor(id).unwrap().is_solid());
}

#[test]
fn a_hit_beyond_twice_the_spawn_health_gibs_the_monster() {
    // A zombieman spawns with 20 health.
    for (damage, death) in [(40, StateLabel::Death), (41, StateLabel::XDeath)] {
        let (mut level, id) = room();
        level.damage_actor(id, damage, Some(player()));
        assert_eq!(label(&level, id), death);
    }
}

#[test]
fn dead_monsters_stop_attacking() {
    let (mut level, id) = room();
    level.damage_actor(id, 1, Some(player()));
    level.damage_actor(id, 19, Some(player()));
    for _ in 0..350 {
        level.step_actors(Some(player()));
    }
    assert!(level.take_player_damage().is_empty());
}

#[test]
fn every_counted_monster_death_adds_a_kill_in_single_player() {
    let (mut level, id) = room();
    let other = level.add_test_monster(point(200., 0.), ZOMBIEMAN);
    assert_eq!(level.kill_totals(), (0, 2));
    level.damage_actor(id, 20, Some(player()));
    assert_eq!(level.kill_totals(), (1, 2));
    // Classic Doom credits the player with deaths it did not cause too.
    level.damage_actor(other, 20, None);
    assert_eq!(level.kill_totals(), (2, 2));
}
