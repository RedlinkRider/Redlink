use super::super::state_arguments::tests::{
    STAND, ZOMBIEMAN, acting_with, player_at, run, state,
};
use crate::level::{ActorTarget, MapPoint};
use redlink_definitions::StateId;
use redlink_definitions::actors::ActionFunction;

/// A state of the zombieman to jump to, which does nothing.
const PAIN: StateId = StateId(188);
const JUMP: i32 = 188;
const UNIT: i32 = 0x1_0000;

#[test]
fn a_jump_by_health_needs_less_than_the_number() {
    for (health, expected) in [(9, PAIN), (10, STAND)] {
        let (mut level, id) =
            acting_with(ActionFunction::JumpIfHealthBelow, &[JUMP, 10]);
        level.actor_mut(id).unwrap().health = health;
        run(&mut level, id, None);
        assert_eq!(state(&level, id), Some(expected));
    }
}

#[test]
fn a_jump_by_distance_or_sight_looks_at_the_target() {
    let near = ActionFunction::JumpIfTargetCloser;
    let seen = ActionFunction::JumpIfTargetInSight;
    // The actor faces east.
    for (action, argument, x, expected) in [
        (near, 101 * UNIT, 100.0, PAIN),
        (near, 100 * UNIT, 100.0, STAND),
        (seen, 0, -100.0, PAIN),
        (seen, 90 * UNIT, -100.0, STAND),
        (seen, 90 * UNIT, 100.0, PAIN),
    ] {
        let (mut level, id) = acting_with(action, &[JUMP, argument]);
        run(&mut level, id, Some(player_at(x)));
        assert_eq!(state(&level, id), Some(STAND), "without a target");
        level.actor_mut(id).unwrap().target = Some(ActorTarget::Player);
        run(&mut level, id, Some(player_at(x)));
        assert_eq!(state(&level, id), Some(expected), "{action:?} {x}");
    }
}

#[test]
fn a_missiles_target_is_who_fired_it() {
    let (mut level, id) =
        acting_with(ActionFunction::JumpIfTargetCloser, &[JUMP, 100 * UNIT]);
    let far = level.add_test_monster(MapPoint { x: 300., y: 0. }, ZOMBIEMAN);
    let actor = level.actor_mut(id).unwrap();
    actor.shooter = Some(ActorTarget::Player);
    actor.target = Some(ActorTarget::Actor(far));
    run(&mut level, id, Some(player_at(50.0)));
    assert_eq!(state(&level, id), Some(PAIN));
}

#[test]
fn a_jump_by_flags_needs_all_of_them() {
    const SOLID_SHOOTABLE: i32 = 0x6;
    const LOW_GRAVITY: i32 = 0x1;
    for (flags, mbf21, expected) in [
        (SOLID_SHOOTABLE, 0, PAIN),
        (SOLID_SHOOTABLE | 0x200, 0, STAND),
        (SOLID_SHOOTABLE, LOW_GRAVITY, STAND),
    ] {
        let (mut level, id) =
            acting_with(ActionFunction::JumpIfFlagsSet, &[JUMP, flags, mbf21]);
        run(&mut level, id, None);
        assert_eq!(state(&level, id), Some(expected));
    }
}

#[test]
fn a_jump_to_state_0_removes_the_actor() {
    let (mut level, id) =
        acting_with(ActionFunction::JumpIfHealthBelow, &[0, 1000]);
    run(&mut level, id, None);
    assert!(level.actor(id).is_none());
}
