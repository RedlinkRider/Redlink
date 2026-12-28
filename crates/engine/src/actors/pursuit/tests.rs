use super::*;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::level::MapPoint;
use redlink_definitions::{CompatOption, CompatOptions};

const ZOMBIEMAN: u16 = 3004;
const IMP: u16 = 3001;

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

const PLAYER: SightBody = SightBody {
    position: MapPoint { x: -400., y: 0. },
    feet_z: 0.,
    height: 56.,
};

/// An open room 1024 units wide, under the rules of `level`.
fn room(level: CompatLevel, options: CompatOptions) -> RuntimeLevel {
    let (a, b) = (point(-512., -512.), point(512., -512.));
    let (c, d) = (point(512., 512.), point(-512., 512.));
    let walls = [(a, b), (b, c), (c, d), (d, a)]
        .map(|(start, end)| (start, end, Some(0), None, 0));
    let mut room =
        RuntimeLevel::test_level(&[(0., 128.)], &walls, PLAYER.position);
    room.set_test_profile(
        CompatibilityProfile::new(GameFamily::Doom, level)
            .with_options(options),
    );
    room
}

fn target(level: &RuntimeLevel, id: ActorId) -> Option<ActorTarget> {
    level.actor(id).unwrap().target
}

/// An imp that hunted the player, until a zombieman hurt it and died.
fn after_a_fight(level: CompatLevel) -> (RuntimeLevel, ActorId) {
    let mut level = room(level, CompatOptions::default());
    let imp = level.add_test_monster(point(100., 0.), IMP);
    let zombie = level.add_test_monster(point(200., 0.), ZOMBIEMAN);
    level.actor_mut(imp).unwrap().target = Some(ActorTarget::Player);
    level.damage_by_actor(imp, 1, zombie, Some(PLAYER));
    assert_eq!(target(&level, imp), Some(ActorTarget::Actor(zombie)));
    level.damage_actor(zombie, 1000, None);
    // The player is behind it, where it does not look.
    level.actor_mut(imp).unwrap().angle_degrees = 0;
    (level, imp)
}

#[test]
fn from_boom_on_a_monster_returns_to_the_enemy_it_had() {
    for (level, returns) in [
        (CompatLevel::Doom19, false),
        (CompatLevel::Boom, true),
        (CompatLevel::Mbf, true),
    ] {
        let (mut level, imp) = after_a_fight(level);
        let found = level.look_for_target(imp, Some(PLAYER), false);
        assert_eq!(found, returns);
        assert_eq!(target(&level, imp) == Some(ActorTarget::Player), returns);
    }
    // Nobody goes back to the dead.
    let (mut level, imp) = after_a_fight(CompatLevel::Boom);
    assert!(!level.look_for_target(imp, None, false));
}

#[test]
fn a_wad_can_forbid_infighting() {
    let options =
        CompatOptions::default().with(CompatOption::MonsterInfighting, false);
    let mut level = room(CompatLevel::Mbf, options);
    let imp = level.add_test_monster(point(100., 0.), IMP);
    let zombie = level.add_test_monster(point(200., 0.), ZOMBIEMAN);
    level.damage_by_actor(imp, 1, zombie, Some(PLAYER));
    assert_eq!(target(&level, imp), None);
    level.damage_actor(imp, 1, Some(PLAYER));
    assert_eq!(target(&level, imp), Some(ActorTarget::Player));
}

#[test]
fn only_mbf_monsters_look_for_another_target_from_time_to_time() {
    for (level, rethinks) in
        [(CompatLevel::Mbf, true), (CompatLevel::Mbf21, false)]
    {
        let options = CompatOptions::default()
            .with(CompatOption::MonsterInfighting, false);
        let mut level = room(level, options);
        let imp = level.add_test_monster(point(100., 0.), IMP);
        let zombie = level.add_test_monster(point(200., 0.), ZOMBIEMAN);
        let actor = level.actor_mut(imp).unwrap();
        actor.target = Some(ActorTarget::Actor(zombie));
        let body = level.actor(zombie).unwrap().sight_body();
        assert_eq!(level.changes_target(imp, body, Some(PLAYER)), rethinks);
        let player = target(&level, imp) == Some(ActorTarget::Player);
        assert_eq!(player, rethinks);
        let threshold = level.actor(imp).unwrap().threshold;
        assert_eq!(threshold, if rethinks { 60 } else { 0 });
    }
}

#[test]
fn monsters_help_a_badly_hurt_friend_if_the_wad_says_so() {
    for helps in [false, true] {
        let options =
            CompatOptions::default().with(CompatOption::HelpFriends, helps);
        let mut level = room(CompatLevel::Mbf21, options);
        let imp = level.add_test_monster(point(100., 0.), IMP);
        let hurt = level.add_test_monster(point(200., 0.), IMP);
        let friend = level.add_test_monster(point(300., 0.), IMP);
        level.actor_mut(friend).unwrap().flags.friend = true;
        level.actor_mut(imp).unwrap().target = Some(ActorTarget::Player);
        let actor = level.actor_mut(hurt).unwrap();
        actor.target = Some(ActorTarget::Actor(friend));
        (actor.health, actor.just_hit) = (10, true);
        let ids = level.start_actor_tic();
        level.end_actor_tic(ids);
        // The search may end at a healthy one first.
        let turns =
            (0..50).any(|_| level.changes_target(imp, PLAYER, Some(PLAYER)));
        assert_eq!(turns, helps);
    }
}
