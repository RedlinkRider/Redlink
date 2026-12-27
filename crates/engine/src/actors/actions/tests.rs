use crate::level::approx_distance;
use crate::level::{
    ActorId, ActorState, ActorTarget, MapPoint, RuntimeLevel, SightBody,
};
use redlink_definitions::SoundEffect;
use redlink_definitions::actors::ActionFunction;
use redlink_definitions::actors::StateLabel;
use redlink_definitions::{GameDefinitions, State, StateId};

const ZOMBIEMAN: u16 = 3004;
const IMP: u16 = 3001;
const DEMON: u16 = 3002;
const LOST_SOUL: u16 = 3006;
const MANCUBUS: u16 = 67;
const CHAINGUNNER: u16 = 65;
const WOLF_SS: u16 = 84;
const SPIDER: u16 = 7;
const CYBERDEMON: u16 = 16;
const BARREL: u16 = 2035;

/// One open room at the origin, with no monsters.
fn open_room() -> RuntimeLevel {
    let point = |x, y| MapPoint { x, y };
    RuntimeLevel::test_level(
        &[(0.0, 128.0)],
        &[
            (point(-512.0, -512.0), point(512.0, -512.0), Some(0), None, 0),
            (point(512.0, -512.0), point(512.0, 512.0), Some(0), None, 0),
            (point(512.0, 512.0), point(-512.0, 512.0), Some(0), None, 0),
            (point(-512.0, 512.0), point(-512.0, -512.0), Some(0), None, 0),
        ],
        point(0.0, 0.0),
    )
}

/// One open room with a zombieman at the origin facing east.
fn room_with_zombieman() -> (RuntimeLevel, ActorId) {
    let point = |x, y| MapPoint { x, y };
    let mut level = open_room();
    let thing = level.add_test_thing(point(0.0, 0.0), 0.0, ZOMBIEMAN, 0);
    let thing = *level.thing(thing).unwrap();
    let definition = GameDefinitions::builtin().map_actor(ZOMBIEMAN).unwrap();
    let id = level.spawn_map_monster(&thing, definition).unwrap();
    (level, id)
}

fn player_at(x: f64, y: f64) -> SightBody {
    SightBody { position: MapPoint { x, y }, feet_z: 0.0, height: 56.0 }
}

fn run(level: &mut RuntimeLevel, player: Option<SightBody>, tics: u32) {
    for _ in 0..tics {
        level.step_actors(player);
    }
}

fn label(level: &RuntimeLevel, id: ActorId) -> StateLabel {
    level.actor(id).unwrap().state().unwrap().label().unwrap()
}

#[test]
fn a_player_in_front_wakes_the_monster_at_its_next_look() {
    let (mut level, id) = room_with_zombieman();
    run(&mut level, Some(player_at(256.0, 128.0)), 10);
    assert_eq!(label(&level, id), StateLabel::See);
    assert_eq!(level.actor(id).unwrap().target(), Some(ActorTarget::Player));
}

#[test]
fn a_player_behind_is_noticed_only_within_melee_range() {
    let (mut level, id) = room_with_zombieman();
    run(&mut level, Some(player_at(-256.0, 0.0)), 100);
    assert_eq!(label(&level, id), StateLabel::Spawn);
    assert_eq!(level.actor(id).unwrap().target(), None);
    run(&mut level, Some(player_at(-48.0, 0.0)), 20);
    assert_eq!(label(&level, id), StateLabel::See);
}

#[test]
fn without_a_live_player_monsters_keep_looking() {
    let (mut level, id) = room_with_zombieman();
    run(&mut level, None, 100);
    assert_eq!(label(&level, id), StateLabel::Spawn);
}

#[test]
fn map_monsters_face_their_angle_rounded_down_to_45_degrees() {
    for (map_angle, facing) in [
        (0, 0),
        (44, 0),
        (100, 90),
        (359, 315),
        (405, 45),
        (-44, 0),
        (-90, 270),
    ] {
        let (mut level, _) = room_with_zombieman();
        let thing = level.add_test_thing(
            MapPoint { x: 0.0, y: 200.0 },
            0.0,
            ZOMBIEMAN,
            0,
        );
        let mut thing = *level.thing(thing).unwrap();
        thing.angle_degrees = u16::from_ne_bytes(i16::to_ne_bytes(map_angle));
        let definition =
            GameDefinitions::builtin().map_actor(ZOMBIEMAN).unwrap();
        let id = level.spawn_map_monster(&thing, definition).unwrap();
        assert_eq!(level.actor(id).unwrap().angle_degrees(), facing);
    }
}

#[test]
fn approximate_distance_follows_the_classic_octagon() {
    assert!((approx_distance(3.0, -4.0) - 5.5).abs() < f64::EPSILON);
    assert!((approx_distance(-64.0, 0.0) - 64.0).abs() < f64::EPSILON);
}

#[test]
fn hoof_metal_and_spider_steps_emit_their_actor_position_sounds() {
    let (mut level, id) = room_with_zombieman();
    let position = level.actor(id).unwrap().position();
    for (action, lump) in [
        (ActionFunction::Hoof, "DSHOOF"),
        (ActionFunction::Metal, "DSMETAL"),
        (ActionFunction::BabyMetal, "DSBSPWLK"),
    ] {
        level.call_action(id, action, None);
        let sounds: Vec<_> = level.take_sound_events().collect();
        assert_eq!(sounds.len(), 1);
        assert_eq!(
            sounds[0].effect,
            redlink_definitions::SoundEffect::Monster(lump)
        );
        assert_eq!(sounds[0].position, Some(position));
    }
}

/// An open room with monster `type_id` at the origin targeting `target`.
fn monster_room(
    type_id: u16,
    target: Option<ActorTarget>,
) -> (RuntimeLevel, ActorId) {
    let mut level = open_room();
    let id = level.add_test_monster(MapPoint { x: 0.0, y: 0.0 }, type_id);
    level.actor_mut(id).unwrap().target = target;
    (level, id)
}

/// The monster sound lumps played since the last call.
fn monster_sounds(level: &mut RuntimeLevel) -> Vec<&'static str> {
    level
        .take_sound_events()
        .filter_map(|event| match event.effect {
            SoundEffect::Monster(lump) => Some(lump),
            _ => None,
        })
        .collect()
}

#[test]
fn a_demon_bites_silently_and_its_melee_entry_plays_the_attack_sound() {
    let (mut level, demon) = monster_room(DEMON, Some(ActorTarget::Player));
    let near = Some(player_at(40.0, 0.0));
    level.call_action(demon, ActionFunction::SargAttack, near);
    assert!(monster_sounds(&mut level).is_empty());
    level.call_action(demon, ActionFunction::Chase, near);
    assert_eq!(label(&level, demon), StateLabel::Melee);
    assert_eq!(monster_sounds(&mut level), ["DSSGTATK"]);
}

#[test]
fn an_imp_claws_with_its_sound_in_melee_range_and_throws_silently() {
    let (mut level, imp) = monster_room(IMP, Some(ActorTarget::Player));
    level.call_action(
        imp,
        ActionFunction::TroopAttack,
        Some(player_at(300.0, 0.0)),
    );
    assert!(!monster_sounds(&mut level).contains(&"DSCLAW"));
    level.call_action(
        imp,
        ActionFunction::TroopAttack,
        Some(player_at(40.0, 0.0)),
    );
    assert_eq!(monster_sounds(&mut level), ["DSCLAW"]);
}

#[test]
fn gunners_spiders_and_the_attacks_with_a_target_play_their_sounds() {
    for (type_id, action, lump) in [
        (ZOMBIEMAN, ActionFunction::PosAttack, "DSPISTOL"),
        (CHAINGUNNER, ActionFunction::CPosAttack, "DSSHOTGN"),
        (WOLF_SS, ActionFunction::CPosAttack, "DSSHOTGN"),
        (SPIDER, ActionFunction::SPosAttack, "DSSHOTGN"),
        (LOST_SOUL, ActionFunction::SkullAttack, "DSSKLATK"),
        (MANCUBUS, ActionFunction::FatRaise, "DSMANATK"),
    ] {
        let (mut level, id) = monster_room(type_id, Some(ActorTarget::Player));
        level.call_action(id, action, Some(player_at(300.0, 0.0)));
        assert_eq!(monster_sounds(&mut level), [lump], "{action:?}");
    }
}

#[test]
fn attacks_without_a_target_play_no_sound() {
    for (type_id, action) in [
        (ZOMBIEMAN, ActionFunction::PosAttack),
        (CHAINGUNNER, ActionFunction::CPosAttack),
        (SPIDER, ActionFunction::SPosAttack),
        (LOST_SOUL, ActionFunction::SkullAttack),
    ] {
        let (mut level, id) = monster_room(type_id, None);
        level.call_action(id, action, Some(player_at(300.0, 0.0)));
        assert!(monster_sounds(&mut level).is_empty(), "{action:?}");
    }
}

#[test]
fn an_exploding_barrel_screams_its_death_sound() {
    let (mut level, barrel) = monster_room(BARREL, None);
    level.call_action(barrel, ActionFunction::Scream, None);
    assert_eq!(monster_sounds(&mut level), ["DSBAREXP"]);
}

#[test]
fn a_gunner_wakes_with_one_of_its_three_sight_sounds_drawn_from_the_rng() {
    let (mut level, id) = monster_room(ZOMBIEMAN, None);
    let mut lumps = Vec::new();
    for _ in 0..30 {
        level.effect_sound(
            id,
            |sounds| sounds.see,
            redlink_definitions::SoundId::sight_variants,
        );
        lumps.extend(monster_sounds(&mut level));
    }
    assert_eq!(lumps.len(), 30);
    for lump in ["DSPOSIT1", "DSPOSIT2", "DSPOSIT3"] {
        assert!(lumps.contains(&lump), "{lump} never chosen");
    }
}

#[test]
fn a_gunner_draws_one_random_number_for_its_sight_sound() {
    let (mut level, id) = monster_room(ZOMBIEMAN, None);
    let draws = level.random_draws();
    level.effect_sound(
        id,
        |sounds| sounds.see,
        redlink_definitions::SoundId::sight_variants,
    );
    assert_eq!(level.random_draws(), draws + 1);
}

#[test]
fn a_gunner_dies_with_one_of_its_three_death_sounds() {
    let (mut level, id) = monster_room(CHAINGUNNER, None);
    let mut lumps = Vec::new();
    for _ in 0..30 {
        level.call_action(id, ActionFunction::Scream, None);
        lumps.extend(monster_sounds(&mut level));
    }
    assert_eq!(lumps.len(), 30);
    for lump in ["DSPODTH1", "DSPODTH2", "DSPODTH3"] {
        assert!(lumps.contains(&lump), "{lump} never chosen");
    }
}

#[test]
fn a_demon_wakes_with_its_fixed_sight_sound_and_draws_no_random_number() {
    let (mut level, demon) = monster_room(DEMON, None);
    let draws = level.random_draws();
    level.effect_sound(
        demon,
        |sounds| sounds.see,
        redlink_definitions::SoundId::sight_variants,
    );
    assert_eq!(level.random_draws(), draws);
    assert_eq!(monster_sounds(&mut level), ["DSSGTSIT"]);
}

#[test]
fn an_imp_dies_with_one_of_its_two_death_sounds() {
    for _ in 0..10 {
        let (mut level, imp) = monster_room(IMP, None);
        level.call_action(imp, ActionFunction::Scream, None);
        let sounds = monster_sounds(&mut level);
        assert!(matches!(sounds.as_slice(), ["DSBGDTH1"] | ["DSBGDTH2"]));
    }
}

#[test]
fn the_cyberdemon_wakes_and_dies_at_full_volume() {
    let (mut level, cyberdemon) = monster_room(CYBERDEMON, None);
    level.call_action(
        cyberdemon,
        ActionFunction::Look,
        Some(player_at(300.0, 0.0)),
    );
    level.call_action(cyberdemon, ActionFunction::Scream, None);
    let sounds: Vec<_> = level
        .take_sound_events()
        .filter(|event| event.effect.digital_lump().starts_with("DSCYB"))
        .collect();
    let lumps: Vec<_> = sounds.iter().map(|event| event.effect).collect();
    assert_eq!(
        lumps,
        [SoundEffect::Monster("DSCYBSIT"), SoundEffect::Monster("DSCYBDTH")]
    );
    assert!(sounds.iter().all(|event| event.position.is_none()));
}

#[test]
fn a_cycle_of_states_without_tics_ends_at_the_last_of_them() {
    // The zombieman chases through states 176 to 183.
    let (mut level, id) = room_with_zombieman();
    level.patch_test_definitions(|game| {
        for (id, next) in [(176, 177), (177, 176)] {
            let old = *game.state(StateId(id)).unwrap();
            let next = StateId(next);
            let state = State { tics: 0, action: None, next, ..old };
            game.replace_state(StateId(id), state);
        }
    });
    let state = level.actor(id).unwrap().state().unwrap();
    let state = state.restored(level.definitions()).unwrap();
    level.actor_mut(id).unwrap().state = Some(state);
    level.enter_label(id, StateLabel::See, None);
    let state =
        |level: &RuntimeLevel| level.actor(id)?.state().map(ActorState::id);
    assert_eq!(state(&level), Some(StateId(177)));
    // As in the original, a state that starts a tic at zero never ends.
    run(&mut level, None, 5);
    assert_eq!(state(&level), Some(StateId(177)));
}
