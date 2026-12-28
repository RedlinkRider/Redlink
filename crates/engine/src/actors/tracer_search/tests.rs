use super::super::state_arguments::tests::{
    ZOMBIEMAN, acting_with, player_at, run,
};
use crate::level::{ActorTarget, MapPoint};
use redlink_definitions::actors::ActionFunction;

const UNIT: i32 = 0x1_0000;

#[test]
fn a_seeker_finds_the_nearest_enemy_of_who_fired_it() {
    let (mut level, id) = acting_with(ActionFunction::FindTracer, &[]);
    let far = level.add_test_monster(MapPoint { x: 400., y: 0. }, ZOMBIEMAN);
    let near = level.add_test_monster(MapPoint { x: -200., y: 0. }, ZOMBIEMAN);
    level.actor_mut(id).unwrap().shooter = Some(ActorTarget::Player);
    run(&mut level, id, Some(player_at(50.0)));
    let sought =
        |level: &crate::level::RuntimeLevel| level.actor(id).unwrap().sought();
    assert_eq!(sought(&level), Some(ActorTarget::Actor(near)));
    // It keeps what it has found.
    level.remove_actor(near);
    run(&mut level, id, Some(player_at(50.0)));
    assert_eq!(sought(&level), Some(ActorTarget::Actor(near)));

    // A monster's seeks the player, not another monster.
    let actor = level.actor_mut(id).unwrap();
    actor.shooter = Some(ActorTarget::Actor(far));
    actor.seek(None);
    run(&mut level, id, Some(player_at(300.0)));
    assert_eq!(sought(&level), Some(ActorTarget::Player));
}

#[test]
fn a_seeker_looks_only_as_far_and_wide_as_the_state_says() {
    for (view, blocks, x, found) in [
        (90, 3, 300.0, true),
        (90, 1, 300.0, false),
        (90, 3, -300.0, false),
        (0, 3, -300.0, true),
    ] {
        let (mut level, id) =
            acting_with(ActionFunction::FindTracer, &[view * UNIT, blocks]);
        level.add_test_monster(MapPoint { x, y: 0.0 }, ZOMBIEMAN);
        level.actor_mut(id).unwrap().shooter = Some(ActorTarget::Player);
        run(&mut level, id, None);
        assert_eq!(level.actor(id).unwrap().sought().is_some(), found);
    }
}
