use super::super::state_arguments::tests::{
    ZOMBIEMAN, acting_with, player_at, run,
};
use crate::level::{
    ActorId, ActorTarget, MapPoint, RuntimeActor, RuntimeLevel,
};
use redlink_definitions::actors::{ActionFunction, ActorClass};

const UNIT: i32 = 0x1_0000;

fn number(class: ActorClass) -> i32 {
    class.thing_number().unwrap().cast_signed()
}

fn other_than(level: &RuntimeLevel, id: ActorId) -> RuntimeActor {
    *level.actors().find(|it| it.id() != id).unwrap()
}

fn near(one: f64, other: f64) -> bool {
    (one - other).abs() < 1e-6
}

#[test]
fn a_projectile_leaves_by_the_course_the_state_gives() {
    let ball = number(ActorClass::DoomImpBall);
    // Turned to the left and up, from 10 units to the right and 5 higher.
    let arguments = [ball, 90 * UNIT, 45 * UNIT, 10 * UNIT, 5 * UNIT];
    let (mut level, id) =
        acting_with(ActionFunction::MonsterProjectile, &arguments);
    level.actor_mut(id).unwrap().target = Some(ActorTarget::Player);
    run(&mut level, id, Some(player_at(300.0)));
    let ball = other_than(&level, id);
    let [x, y, z] = ball.momentum;
    assert!(near(x, 0.0) && near(y, 10.0) && near(z, 10.0), "{x} {y} {z}");
    // Half a move ahead, as any missile.
    let MapPoint { x, y } = ball.position();
    assert!(near(x, 5.0) && near(y, -10.0), "{x} {y}");
    assert_eq!((ball.feet_z(), ball.angle_degrees()), (37.0, 90));
    assert_eq!(ball.owner_or_target(), Some(ActorTarget::Actor(id)));
    assert_eq!(ball.sought(), Some(ActorTarget::Player));
}

#[test]
fn an_object_appears_beside_its_spawner_with_its_speed() {
    let imp = number(ActorClass::DoomImp);
    let arguments = [imp, 90, 40, 8, 16, 3, 1, 2]
        .into_iter()
        .enumerate()
        .map(|(index, it)| if index == 0 { it } else { it * UNIT })
        .collect::<Vec<_>>();
    let (mut level, id) = acting_with(ActionFunction::SpawnObject, &arguments);
    run(&mut level, id, None);
    let object = other_than(&level, id);
    assert_eq!(object.state().unwrap().class(), ActorClass::DoomImp);
    // Ahead is north for one turned by 90 degrees.
    let MapPoint { x, y } = object.position();
    assert!(near(x, -8.0) && near(y, 40.0), "{x} {y}");
    let [x, y, z] = object.momentum;
    assert!(near(x, -1.0) && near(y, 3.0) && near(z, 2.0), "{x} {y} {z}");
    assert_eq!(object.feet_z(), 16.0);
    assert_eq!(object.owner_or_target(), None);
}

#[test]
fn a_missile_spawned_belongs_to_its_spawner() {
    let ball = number(ActorClass::DoomImpBall);
    let (mut level, id) = acting_with(ActionFunction::SpawnObject, &[ball]);
    level.actor_mut(id).unwrap().target = Some(ActorTarget::Player);
    run(&mut level, id, None);
    let ball = other_than(&level, id);
    assert_eq!(ball.owner_or_target(), Some(ActorTarget::Actor(id)));
    assert_eq!(ball.sought(), Some(ActorTarget::Player));
}

#[test]
fn a_seeker_turns_by_half_the_angle_up_to_its_most() {
    let seek = ActionFunction::SeekTracer;
    let sought = MapPoint { x: 0.0, y: 200.0 };
    for (threshold, most, expected) in [(5, 60, 45), (5, 20, 20), (100, 20, 90)]
    {
        let (mut level, id) =
            acting_with(seek, &[threshold * UNIT, most * UNIT]);
        let other = level.add_test_monster(sought, ZOMBIEMAN);
        let actor = level.actor_mut(id).unwrap();
        actor.seek(Some(ActorTarget::Actor(other)));
        run(&mut level, id, None);
        let actor = level.actor(id).unwrap();
        assert_eq!(actor.angle_degrees(), expected);
        // What it seeks is gone once it is dead.
        level.kill_actor(other, false, None);
        run(&mut level, id, None);
        assert_eq!(level.actor(id).unwrap().sought(), None);
    }
}
