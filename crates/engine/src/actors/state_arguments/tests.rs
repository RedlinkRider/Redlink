use crate::level::{ActorId, ActorTarget, MapPoint, RuntimeLevel, SightBody};
use redlink_definitions::actors::{ActionFunction, ActorClass};
use redlink_definitions::{SoundEffect, State, StateId};

pub(in crate::actors) const ZOMBIEMAN: u16 = 3004;
/// Its first state.
pub(in crate::actors) const STAND: StateId = StateId(174);

/// An open room with a zombieman facing east at the origin that has just
/// entered its first state, which `change` changed.
fn in_state(change: impl FnOnce(&mut State)) -> (RuntimeLevel, ActorId) {
    let point = |x, y| MapPoint { x, y };
    let (a, b) = (point(-512.0, -512.0), point(512.0, -512.0));
    let (c, d) = (point(512.0, 512.0), point(-512.0, 512.0));
    let walls = [(a, b), (b, c), (c, d), (d, a)]
        .map(|(start, end)| (start, end, Some(0), None, 0));
    let mut level =
        RuntimeLevel::test_level(&[(0.0, 128.0)], &walls, point(0.0, 0.0));
    let id = level.add_test_monster(point(0.0, 0.0), ZOMBIEMAN);
    level.patch_test_definitions(|game| {
        let mut state = *game.state(STAND).unwrap();
        change(&mut state);
        game.replace_state(STAND, state);
    });
    let state = level.actor(id).unwrap().state().unwrap();
    let state = state.restored(level.definitions()).unwrap();
    level.actor_mut(id).unwrap().state = state.enter_numbered(STAND);
    (level, id)
}

/// [`in_state`] with a state that lasts `tics` and runs `action` with `misc`.
fn acting(
    action: ActionFunction,
    misc: [i32; 2],
    tics: i32,
) -> (RuntimeLevel, ActorId) {
    in_state(|state| {
        (state.action, state.misc, state.tics) = (Some(action), misc, tics);
    })
}

/// [`in_state`] with a state of 10 tics that runs `action` with `arguments`.
pub(in crate::actors) fn acting_with(
    action: ActionFunction,
    arguments: &[i32],
) -> (RuntimeLevel, ActorId) {
    in_state(|state| {
        (state.action, state.tics) = (Some(action), 10);
        for (index, &value) in arguments.iter().enumerate() {
            state.arguments.set(index, value);
        }
    })
}

pub(in crate::actors) fn run(
    level: &mut RuntimeLevel,
    id: ActorId,
    player: Option<SightBody>,
) {
    let state = level.actor(id).unwrap().state().unwrap();
    level.run_entered_state(id, *state, player);
}

pub(in crate::actors) fn player_at(x: f64) -> SightBody {
    let position = MapPoint { x, y: 0.0 };
    SightBody { position, feet_z: 0.0, height: 56.0 }
}

pub(in crate::actors) fn state(
    level: &RuntimeLevel,
    id: ActorId,
) -> Option<StateId> {
    level.actor(id)?.state().map(|state| state.id())
}

#[test]
fn turn_adds_to_the_angle_and_face_sets_it() {
    for (action, angle, expected) in [
        (ActionFunction::Turn, 45, 135),
        (ActionFunction::Turn, -100, 350),
        (ActionFunction::Face, 45, 45),
        (ActionFunction::Face, -90, 270),
    ] {
        let (mut level, id) = acting(action, [angle, 0], 10);
        level.actor_mut(id).unwrap().angle_degrees = 90;
        run(&mut level, id, None);
        assert_eq!(level.actor(id).unwrap().angle_degrees(), expected);
    }
}

#[test]
fn spawn_brings_the_numbered_thing_at_its_height() {
    let imp = ActorClass::DoomImp;
    let number = imp.thing_number().unwrap().cast_signed();
    let (mut level, id) = acting(ActionFunction::Spawn, [number, 24], 10);
    run(&mut level, id, None);
    let brought = level.actors().find(|it| it.id() != id).unwrap();
    assert_eq!(brought.state().unwrap().class(), imp);
    assert_eq!(brought.feet_z(), 24.0);
    assert!(brought.is_solid() && brought.is_shootable());
    // A new thing adds nothing to what the map counts.
    assert_eq!(brought.map_thing(), None);
    let game = level.definitions();
    assert!(game.spawned_classes(ActorClass::ZombieMan).contains(&imp));

    for number in [0, -3, 30_000] {
        let (mut level, id) = acting(ActionFunction::Spawn, [number, 0], 10);
        run(&mut level, id, None);
        assert_eq!(level.actors().count(), 1);
    }
}

#[test]
fn scratch_hits_only_in_melee_range() {
    // Sound 1 is the pistol's.
    let sounds = |level: &mut RuntimeLevel| {
        level.take_sound_events().map(|it| it.effect).collect::<Vec<_>>()
    };
    let (mut level, id) = acting(ActionFunction::Scratch, [7, 1], 10);
    let victim =
        level.add_test_monster(MapPoint { x: 40.0, y: 0.0 }, ZOMBIEMAN);
    level.actor_mut(id).unwrap().target = Some(ActorTarget::Actor(victim));
    run(&mut level, id, None);
    assert_eq!(level.actor(victim).unwrap().health(), 13);
    assert_eq!(
        sounds(&mut level).first(),
        Some(&SoundEffect::Monster("DSPISTOL"))
    );

    let (mut level, id) = acting(ActionFunction::Scratch, [7, 1], 10);
    level.actor_mut(id).unwrap().target = Some(ActorTarget::Player);
    run(&mut level, id, Some(player_at(300.0)));
    assert!(sounds(&mut level).is_empty());
}

#[test]
fn play_sound_is_heard_from_the_thing_or_everywhere() {
    for (second, positioned) in [(0, true), (1, false)] {
        let (mut level, id) = acting(ActionFunction::PlaySound, [1, second], 9);
        run(&mut level, id, None);
        let sound = level.take_sound_events().next().unwrap();
        assert_eq!(sound.effect, SoundEffect::Monster("DSPISTOL"));
        assert_eq!(sound.position.is_some(), positioned);
    }
}

#[test]
fn detonate_hurts_by_the_things_own_damage() {
    let (mut level, id) = acting(ActionFunction::Detonate, [0, 0], 10);
    with_damage(&mut level, id, 30);
    // 15 units from its edge.
    let victim =
        level.add_test_monster(MapPoint { x: 35.0, y: 0.0 }, ZOMBIEMAN);
    level.call_action(id, ActionFunction::Detonate, None);
    assert_eq!(level.actor(victim).unwrap().health(), 5);
}

#[test]
fn die_kills_the_thing_itself() {
    let (mut level, id) = acting(ActionFunction::Die, [0, 0], 10);
    run(&mut level, id, None);
    let actor = level.actor(id).unwrap();
    assert!(!actor.is_alive() && !actor.is_shootable());
    assert_eq!(state(&level, id), Some(StateId(189)));
}

#[test]
fn a_random_jump_goes_to_its_state_by_its_chance() {
    let jump = ActionFunction::RandomJump;
    let (mut level, id) = acting(jump, [188, 256], 10);
    run(&mut level, id, None);
    assert_eq!(state(&level, id), Some(StateId(188)));

    let (mut level, id) = acting(jump, [188, 0], 10);
    run(&mut level, id, None);
    assert_eq!(state(&level, id), Some(STAND));

    // State 0 removes the thing, as in any other change of state.
    let (mut level, id) = acting(jump, [0, 256], 10);
    run(&mut level, id, None);
    assert_eq!(state(&level, id), None);
}

#[test]
fn jumps_back_without_tics_end() {
    let jump = ActionFunction::RandomJump;
    // Back to itself until chance lets it pass on.
    let (mut level, id) = acting(jump, [174, 200], 0);
    run(&mut level, id, None);
    assert_eq!(state(&level, id), Some(StateId(175)));
    // A certain one would go on forever.
    let (mut level, id) = acting(jump, [174, 256], 0);
    run(&mut level, id, None);
    assert_eq!(state(&level, id), Some(STAND));
}

#[test]
fn the_states_of_a_class_include_those_a_jump_reaches() {
    let (level, _) = acting(ActionFunction::RandomJump, [442, 10], 10);
    let states = level.definitions().class_states(ActorClass::ZombieMan);
    assert!(states.contains(&StateId(442)) && states.contains(&StateId(443)));
}

/// Gives a zombieman's explosion this much damage.
fn with_damage(level: &mut RuntimeLevel, id: ActorId, damage: i32) {
    level.patch_test_definitions(|game| {
        let number = ActorClass::ZombieMan.thing_number().unwrap();
        let mut thing = *game.thing(number).unwrap();
        thing.damage = damage;
        game.replace_thing(number, thing);
    });
    let old = level.actor(id).unwrap().state().unwrap();
    let state = old.restored(level.definitions()).unwrap();
    level.actor_mut(id).unwrap().state = Some(state);
}

#[test]
fn a_mushroom_throws_a_square_of_falling_fireballs() {
    // How high and how fast by default, then as the state says.
    for (misc, climb, kept) in
        [([0, 0], 4.0, 0.5), ([2 * 65536, 65536], 2.0, 1.0)]
    {
        let (mut level, id) = acting(ActionFunction::Mushroom, misc, 10);
        with_damage(&mut level, id, 16);
        run(&mut level, id, None);
        let balls: Vec<_> = level
            .actors()
            .filter(|it| it.state().unwrap().class() == ActorClass::FatShot)
            .collect();
        // From -16 to 16 in steps of 8, both ways.
        assert_eq!(balls.len(), 25);
        assert!(balls.iter().all(|it| !it.flags().no_gravity));
        // The last is aimed 16 units out both ways, one tic away.
        let [x, y, z] = balls.last().unwrap().momentum;
        assert!((x.hypot(y) - 20.0 * kept).abs() < 1e-9);
        assert!((x - y).abs() < 1e-9);
        assert_eq!(z, 24.0 * climb * kept);
    }
}
