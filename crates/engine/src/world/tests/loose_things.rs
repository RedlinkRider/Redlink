use serde_json::{from_value, to_value};

use super::*;
use crate::specials::{KeyColor, KeyItem, KeyLock};
use crate::{CompatLevel, RuntimeActor};
use redlink_definitions::{
    ActorDefinition, GameDefinitions, MapData, MapThing, StateId,
};

#[expect(dead_code, reason = "these tests start the level themselves")]
mod room {
    use crate as redlink_engine;
    include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs"));
}

const BLUE_KEY: u16 = 5;
const CLIP: u16 = 2007;
const COLUMN: u16 = 30;
/// Drawn from the ceiling.
const HANGING_BODY: u16 = 53;
const ZOMBIEMAN: u16 = 3004;
/// The room's north wall, 256 units long from west to east.
const LINE: usize = 1;
const CARRY: i32 = 252;
/// What that line's length makes a body on the floor move each tic.
const SPEED: f64 = 256.0 / 32.0;

fn thing(type_id: u16, x: f64, y: f64) -> MapThing {
    MapThing { type_id, x, y, ..room::map().things[0] }
}

/// The room with `things` around the player, and `special` on its wall for
/// the room itself.
fn map(special: i32, things: &[MapThing]) -> MapData {
    let mut map = room::map();
    map.linedefs[LINE].special = special;
    map.things.truncate(1);
    map.things.extend_from_slice(things);
    map
}

fn start(map: &MapData, rules: CompatLevel) -> World {
    start_with(map, rules, GameDefinitions::builtin())
}

fn start_with(
    map: &MapData,
    rules: CompatLevel,
    game: &'static GameDefinitions,
) -> World {
    let profile = RuntimeLevel::start_profile(map, rules);
    let level = RuntimeLevel::start(
        map,
        profile,
        game,
        &|_| None,
        &[],
        Default::default(),
        None,
    )
    .unwrap();
    let body = PlayerBody::spawn(&level).unwrap();
    World::new(level, body)
}

fn run(world: &mut World, tics: u32) {
    for _ in 0..tics {
        world.tick(PlayerCommand::default(), false);
    }
}

/// The editor numbers of the loose things.
fn loose(world: &World) -> Vec<u16> {
    let level = world.level();
    level
        .things()
        .filter(|thing| level.thing_is_loose(thing.id))
        .map(|thing| thing.type_id)
        .collect()
}

fn actor(world: &World, type_id: u16) -> Option<&RuntimeActor> {
    world.level().actors().find(|actor| actor.type_id() == Some(type_id))
}

#[test]
fn a_floor_carries_items_and_decorations_up_to_the_wall() {
    let things = [
        thing(CLIP, -100., 90.),
        thing(COLUMN, -100., -90.),
        thing(HANGING_BODY, -40., 30.),
    ];
    let mut world = start(&map(CARRY, &things), CompatLevel::Boom);
    assert_eq!(loose(&world), [CLIP, COLUMN]);
    assert!(actor(&world, HANGING_BODY).is_none());

    run(&mut world, 20);
    for type_id in [CLIP, COLUMN] {
        let actor = actor(&world, type_id).unwrap();
        assert!(actor.position().x > -50.0, "{type_id}");
        assert!(actor.momentum[0] > SPEED * 0.7, "{type_id}");
        assert_eq!(actor.feet_z(), 0.0);
    }
    run(&mut world, 60);
    for type_id in [CLIP, COLUMN] {
        let actor = actor(&world, type_id).unwrap();
        let gap = 128.0 - actor.radius() - actor.position().x;
        assert!((0.0..=SPEED).contains(&gap), "{type_id}: {gap}");
    }
}

#[test]
fn a_loose_decoration_blocks_the_player() {
    let map = map(CARRY, &[thing(COLUMN, 50., 0.)]);
    let mut world = start(&map, CompatLevel::Boom);
    let ahead = PlayerCommand { forward: 1.0, ..Default::default() };
    for _ in 0..60 {
        world.tick(ahead, false);
        let column = actor(&world, COLUMN).unwrap();
        let gap = column.position().x - world.body().position().x;
        assert!(gap >= 32.0, "{gap}");
    }
}

#[test]
fn things_are_loose_only_where_a_floor_carries() {
    let things = [thing(CLIP, -100., 90.), thing(COLUMN, -100., -90.)];
    // Scrolling the floor alone moves nothing on it.
    for (special, rules) in [
        (0, CompatLevel::Boom),
        (251, CompatLevel::Boom),
        (CARRY, CompatLevel::Doom19),
    ] {
        let mut world = start(&map(special, &things), rules);
        assert_eq!(loose(&world), [0; 0], "{special}");
        assert_eq!(world.level().actors().count(), 0);
        run(&mut world, 20);
        assert_eq!(world.body().position().x, 0.0);
    }
}

#[test]
fn the_player_picks_loose_items_up_where_they_lie_now() {
    let things = [thing(CLIP, -60., 0.), thing(BLUE_KEY, -100., 10.)];
    let mut world = start(&map(CARRY, &things), CompatLevel::Boom);
    assert_eq!(loose(&world), [CLIP, BLUE_KEY]);
    let empty_handed = world.body().inventory();
    run(&mut world, 1);
    assert_eq!(world.level().item_totals().0, 0);
    // The floor carries the player to the wall and the items after them.
    run(&mut world, 60);
    assert!(world.body().position().x > 100.0);
    assert_ne!(world.body().inventory(), empty_handed);
    let blue = KeyLock::Color { color: KeyColor::Blue, item: KeyItem::Card };
    assert!(world.body().has_keys_for(blue));
    let (collected, total) = world.level().item_totals();
    assert_eq!(collected, total);
    assert_eq!(world.level().actors().count(), 0);
}

#[test]
fn a_saved_level_keeps_loose_things_where_they_went() {
    let things = [
        thing(CLIP, -60., 0.),
        thing(BLUE_KEY, -100., 90.),
        thing(COLUMN, -100., -90.),
    ];
    let map = map(CARRY, &things);
    let mut played = start(&map, CompatLevel::Boom);
    for tics in [5, 10, 40] {
        run(&mut played, tics);
        let file = to_value(played.save()).unwrap();
        let mut restored = start(&map, CompatLevel::Boom);
        restored.restore(from_value(file.clone()).unwrap()).unwrap();
        assert_eq!(to_value(restored.save()).unwrap(), file);
        let mut on = played.clone();
        for world in [&mut on, &mut restored] {
            run(world, 40);
        }
        let file = to_value(on.save()).unwrap();
        assert_eq!(to_value(restored.save()).unwrap(), file);
    }
}

/// The built-in definitions, but the first state of these items ends after
/// `tics`.
fn short_lived(items: &[u16], tics: i32) -> &'static GameDefinitions {
    let mut game = GameDefinitions::builtin().clone();
    for &item in items {
        let id = game.map_thing(item).unwrap().states.spawn;
        let mut state = *game.state(id).unwrap();
        (state.tics, state.next) = (tics, StateId::NULL);
        game.replace_state(id, state);
    }
    Box::leak(Box::new(game))
}

#[test]
fn items_whose_states_end_vanish_and_are_no_longer_there_to_take() {
    let game = short_lived(&[CLIP, BLUE_KEY], 10);
    // Out of reach first, then under the player.
    let things = [thing(CLIP, -100., 90.), thing(BLUE_KEY, -100., 90.)];
    let mut world = start_with(&map(0, &things), CompatLevel::Doom19, game);
    assert_eq!(loose(&world), [CLIP, BLUE_KEY]);
    run(&mut world, 12);
    assert_eq!(world.level().actors().count(), 0);
    assert!(world.teleport_player(MapPoint { x: -100., y: 90. }, 0));
    let empty_handed = world.body().inventory();
    run(&mut world, 3);
    assert_eq!(world.body().inventory(), empty_handed);
    let blue = KeyLock::Color { color: KeyColor::Blue, item: KeyItem::Card };
    assert!(!world.body().has_keys_for(blue));
}

#[test]
fn an_item_with_states_can_be_taken_and_saved_while_it_lasts() {
    let game = short_lived(&[CLIP], 3_000);
    let map = map(0, &[thing(CLIP, -100., 90.)]);
    let mut world = start_with(&map, CompatLevel::Doom19, game);
    run(&mut world, 2);
    let file = to_value(world.save()).unwrap();
    let mut restored = start_with(&map, CompatLevel::Doom19, game);
    restored.restore(from_value(file.clone()).unwrap()).unwrap();
    assert_eq!(to_value(restored.save()).unwrap(), file);
    let empty_handed = restored.body().inventory();
    assert!(restored.teleport_player(MapPoint { x: -100., y: 90. }, 0));
    run(&mut restored, 2);
    assert_ne!(restored.body().inventory(), empty_handed);
    assert_eq!(restored.level().item_totals(), (1, 1));
}

#[test]
fn a_monster_drops_its_item_whatever_editor_number_a_patch_gives_it() {
    let mut game = short_lived(&[CLIP], 20).clone();
    let clip = *game.map_thing(CLIP).unwrap();
    let number = clip.class.thing_number().unwrap();
    game.replace_thing(
        number,
        ActorDefinition { editor_number: Some(9_001), ..clip },
    );
    let game = Box::leak(Box::new(game));
    let things = [thing(ZOMBIEMAN, -100., 90.)];
    let mut world = start_with(&map(0, &things), CompatLevel::Doom19, game);
    let zombieman = actor(&world, ZOMBIEMAN).unwrap().id();
    world.level_mut().damage_actor(zombieman, 20, None);
    let drop = actor(&world, 9_001).unwrap();
    assert!(drop.is_dropped());
    let gives = drop.pickup(game).and_then(|it| it.by_sprite);
    assert_eq!(gives, Some(crate::DoomPickupKind::BulletClip));
    // It goes through its states like any other item.
    run(&mut world, 22);
    assert!(actor(&world, 9_001).is_none());
}
