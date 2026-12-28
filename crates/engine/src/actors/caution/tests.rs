use super::*;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::level::{ActorTarget, MoveDirection};
use crate::movers::tests::{corridor, door_sector, p};

const ZOMBIEMAN: u16 = 3004;
const TRIES: usize = 100;

const PLAYER: SightBody = SightBody {
    position: MapPoint { x: -100., y: 0. },
    feet_z: 0.,
    height: 56.,
};

/// A zombieman in the west room that hunts the player there.
fn hunt(level: CompatLevel) -> (RuntimeLevel, ActorId) {
    let mut room = corridor(128., PLAYER.position, &[]);
    room.set_test_profile(CompatibilityProfile::new(GameFamily::Doom, level));
    let id = room.add_test_monster(p(-30., 0.), ZOMBIEMAN);
    room.actor_mut(id).unwrap().target = Some(ActorTarget::Player);
    (room, id)
}

/// How often the zombieman stops after a step east from `x`.
fn stops(level: &mut RuntimeLevel, id: ActorId, x: f64) -> usize {
    (0..TRIES)
        .filter(|_| {
            level.set_actor_pose(id, p(x, 0.), 0.);
            let actor = level.actor_mut(id).unwrap();
            actor.move_direction = Some(MoveDirection::East);
            assert!(level.careful_step(id, Some(PLAYER)));
            level.actor(id).unwrap().move_direction.is_none()
        })
        .count()
}

#[test]
fn mbf_monsters_turn_back_from_moving_ceilings() {
    for (rules, direction, expected) in [
        (CompatLevel::Boom, CeilingDirection::Down, 0..=0),
        (CompatLevel::Mbf, CeilingDirection::Down, TRIES..=TRIES),
        (CompatLevel::Mbf21, CeilingDirection::Up, 50..=TRIES - 1),
    ] {
        let (mut level, id) = hunt(rules);
        assert_eq!(stops(&mut level, id, -24.), 0);
        let door = door_sector(&level);
        level.moving.ceilings.insert(door, direction);
        let stopped = stops(&mut level, id, -24.);
        assert!(expected.contains(&stopped), "{rules:?}: {stopped}");
        // One that is already below goes on, to get out.
        assert_eq!(stops(&mut level, id, -16.), 0);
    }
}

#[test]
fn mbf_monsters_mostly_stay_on_the_lift_of_their_target() {
    const LIFT: i32 = 62;
    for (rules, expected) in
        [(CompatLevel::Boom, 0..=0), (CompatLevel::Mbf, 75..=TRIES)]
    {
        let (mut level, id) = hunt(rules);
        assert_eq!(stops(&mut level, id, -4.), 0);
        level.set_test_sector_tag(1, 7);
        level.set_test_line_tag(5, 7);
        level.set_test_line_special(5, LIFT);
        level.set_test_start();
        let stopped = stops(&mut level, id, -4.);
        assert!(expected.contains(&stopped), "{rules:?}: {stopped}");
        // On the lift it walks as it likes.
        assert_eq!(stops(&mut level, id, -30.), 0);
    }
}
