use super::super::state_arguments::tests::{
    ZOMBIEMAN, acting_with, player_at, run, state,
};
use crate::level::{ActorId, ActorTarget, MapPoint, RuntimeLevel};
use redlink_definitions::actors::{ActionFunction, StateLabel};
use redlink_definitions::{SoundEffect, StateArguments, StateId};
use redlink_resources::MapNodeChild;

const UNIT: i32 = 0x1_0000;

/// A zombieman with 1000 health at `x` for actor `id` to attack.
fn victim(level: &mut RuntimeLevel, id: ActorId, x: f64) -> ActorId {
    let victim = level.add_test_monster(MapPoint { x, y: 0.0 }, ZOMBIEMAN);
    level.actor_mut(victim).unwrap().health = 1000;
    level.actor_mut(id).unwrap().target = Some(ActorTarget::Actor(victim));
    victim
}

fn health_lost(level: &RuntimeLevel, id: ActorId) -> i32 {
    1000 - level.actor(id).unwrap().health()
}

#[test]
fn a_melee_attack_has_its_own_damage_sound_and_reach() {
    let melee = ActionFunction::MonsterMeleeAttack;
    // Sound 1 is the pistol's.
    let arguments = [7, 1, 1, 200 * UNIT];
    for (x, lost) in [(190.0, 7), (220.0, 0)] {
        let (mut level, id) = acting_with(melee, &arguments);
        let victim = victim(&mut level, id, x);
        run(&mut level, id, None);
        assert_eq!(health_lost(&level, victim), lost);
        let heard = level
            .take_sound_events()
            .any(|sound| sound.effect == SoundEffect::Monster("DSPISTOL"));
        assert_eq!(heard, lost > 0);
    }
    // Without arguments it is 3 to 24 within the usual range.
    let (mut level, id) = acting_with(melee, &[]);
    let victim = victim(&mut level, id, 50.0);
    run(&mut level, id, None);
    let lost = health_lost(&level, victim);
    assert!((3..=24).contains(&lost) && lost % 3 == 0, "{lost}");
}

#[test]
fn a_bullet_attack_fires_as_many_as_the_state_says() {
    let bullets = ActionFunction::MonsterBulletAttack;
    let (mut level, id) = acting_with(bullets, &[0, 0, 4, 10, 1]);
    let victim = victim(&mut level, id, 300.0);
    run(&mut level, id, None);
    assert_eq!(health_lost(&level, victim), 40);
}

#[test]
fn radius_damage_and_noise_take_their_place_from_the_level() {
    let (mut level, id) = acting_with(ActionFunction::RadiusDamage, &[100, 50]);
    let victim = victim(&mut level, id, 45.0);
    run(&mut level, id, None);
    assert_eq!(health_lost(&level, victim), 51);

    let (mut level, id) = acting_with(ActionFunction::NoiseAlert, &[]);
    let player = Some(player_at(100.0));
    run(&mut level, id, player);
    assert!(!level.hears_player(id, player));
    level.actor_mut(id).unwrap().target = Some(ActorTarget::Player);
    run(&mut level, id, player);
    assert!(level.hears_player(id, player));
}

#[test]
fn a_noise_alert_starts_where_its_actor_is() {
    let point = |x, y| MapPoint { x, y };
    // Two rooms that share no line: the actor's on the right.
    let mut level = RuntimeLevel::test_level_with_bsp(
        &[(0.0, 128.0); 2],
        &[],
        &[(
            point(0.0, 0.0),
            point(0.0, 1.0),
            MapNodeChild::Subsector(0),
            MapNodeChild::Subsector(1),
        )],
        &[0, 1],
        point(-100.0, 0.0),
    );
    let alarm = level.add_test_monster(point(100.0, 0.0), ZOMBIEMAN);
    let beside = level.add_test_monster(point(200.0, 0.0), ZOMBIEMAN);
    let away = level.add_test_monster(point(-200.0, 0.0), ZOMBIEMAN);
    level.actor_mut(alarm).unwrap().target = Some(ActorTarget::Player);

    let player = Some(player_at(-100.0));
    let noise = ActionFunction::NoiseAlert;
    level.custom_attack(alarm, noise, StateArguments::default(), player);
    assert!(level.hears_player(beside, player));
    assert!(!level.hears_player(away, player));
}

#[test]
fn heal_chase_raises_a_corpse_and_enters_its_state() {
    let (mut level, id) = acting_with(ActionFunction::HealChase, &[188, 1]);
    // Near enough to reach, with room to stand up.
    let corpse = victim(&mut level, id, 44.0);
    level.damage_actor(corpse, 1000, None);
    for _ in 0..100 {
        level.advance_state(corpse, None);
    }
    let actor = level.actor_mut(id).unwrap();
    actor.move_direction = Some(crate::level::MoveDirection::East);
    run(&mut level, id, None);
    assert_eq!(state(&level, id), Some(StateId(188)));
    let raised = level.actor(corpse).unwrap();
    assert!(raised.is_alive());
    assert_eq!(raised.state().unwrap().label(), Some(StateLabel::Raise));
}
