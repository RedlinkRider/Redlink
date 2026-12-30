use super::super::state_arguments::tests::{ZOMBIEMAN, acting_with, player_at};
use super::CustomShooter;
use crate::level::{ActorId, ActorTarget, MapPoint, RuntimeLevel};
use redlink_definitions::StateArguments;
use redlink_definitions::actors::{ActionFunction, ActorClass};

const UNIT: i32 = 0x1_0000;

fn arguments(values: &[i32]) -> StateArguments {
    let mut arguments = StateArguments::default();
    for (index, &value) in values.iter().enumerate() {
        arguments.set(index, value);
    }
    arguments
}

/// The player `distance` east of a zombieman with 1,000 health, facing it.
fn facing(distance: f64) -> (RuntimeLevel, ActorId, CustomShooter) {
    let (mut level, id) = acting_with(ActionFunction::Look, &[]);
    level.actor_mut(id).unwrap().health = 1000;
    let body = player_at(distance);
    (level, id, CustomShooter { body, aim: (180.0, 0.0), berserk: false })
}

fn lost(level: &RuntimeLevel, id: ActorId) -> i32 {
    1000 - level.actor(id).unwrap().health
}

#[test]
fn a_blow_does_its_damage_within_its_reach() {
    let blow = [7, 1, 3 * UNIT, 0, 100 * UNIT];
    for (distance, berserk, expected) in
        [(80.0, false, 7), (80.0, true, 21), (200.0, false, 0)]
    {
        let (mut level, id, mut player) = facing(distance);
        player.berserk = berserk;
        let turned = level.custom_player_attack(
            player,
            ActionFunction::WeaponMeleeAttack,
            arguments(&blow),
        );
        assert_eq!(lost(&level, id), expected, "{distance}");
        assert_eq!(turned.is_some(), expected > 0);
    }
    // The usual blow of a fist does not reach that far, nor grow stronger.
    let (mut level, id, player) = facing(100.0);
    let action = ActionFunction::WeaponMeleeAttack;
    level.custom_player_attack(player, action, arguments(&[]));
    assert_eq!(lost(&level, id), 0);
}

#[test]
fn every_bullet_does_its_damage() {
    let (mut level, id, player) = facing(200.0);
    let action = ActionFunction::WeaponBulletAttack;
    level.custom_player_attack(player, action, arguments(&[0, 0, 4, 9, 1]));
    assert_eq!(lost(&level, id), 36);
}

#[test]
fn a_missile_seeks_whom_the_player_aims_at() {
    let (mut level, id, player) = facing(300.0);
    let rocket = ActorClass::Rocket.thing_number().unwrap().cast_signed();
    // From 8 units to the right of a player who faces west, which is north.
    let course = arguments(&[rocket, 0, 0, 8 * UNIT]);
    let action = ActionFunction::WeaponProjectile;
    level.custom_player_attack(player, action, course);
    let missile = *level.actors().find(|it| it.id() != id).unwrap();
    let MapPoint { x, y } = missile.position();
    assert!((x - 290.0).abs() < 1e-6 && (y - 8.0).abs() < 1e-6, "{x} {y}");
    assert_eq!(missile.owner_or_target(), Some(ActorTarget::Player));
    assert_eq!(missile.sought(), Some(ActorTarget::Actor(id)));
}

#[test]
fn a_missile_with_no_one_to_aim_at_seeks_nothing() {
    let (mut level, id, mut player) = facing(300.0);
    player.aim = (0.0, 0.0);
    let rocket = ActorClass::Rocket.thing_number().unwrap().cast_signed();
    let action = ActionFunction::WeaponProjectile;
    level.custom_player_attack(player, action, arguments(&[rocket]));
    let missile = level.actors().find(|it| it.id() != id).unwrap();
    assert_eq!(missile.sought(), None);
    assert_eq!(level.actor(id).unwrap().health, 1000, "{ZOMBIEMAN}");
}
