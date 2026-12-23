use serde_json::{Value, from_value, json, to_value};

use super::{RestoreError, SavedLevel};
use crate::level::{
    MapPoint, RuntimeActor, RuntimeActorSpawn, RuntimeLevel, SightBody,
};

const PLAYER: MapPoint = MapPoint { x: -300.0, y: 0.0 };

/// A closed room with monsters, as the map starts it.
fn room() -> RuntimeLevel {
    let corners =
        [(-512.0, -512.0), (512.0, -512.0), (512.0, 512.0), (-512.0, 512.0)]
            .map(|(x, y)| MapPoint { x, y });
    let lines: Vec<_> = corners
        .iter()
        .zip(corners.iter().cycle().skip(1))
        .map(|(&start, &end)| (start, end, Some(0), None, 0))
        .collect();
    let mut level = RuntimeLevel::test_level(&[(0.0, 128.0)], &lines, PLAYER);
    for (x, y, type_id) in [
        (200.0, 150.0, 3001),
        (300.0, 0.0, 3004),
        (250.0, 100.0, 9),
        (100.0, -200.0, 3002),
        (100.0, 300.0, 3006),
    ] {
        level.add_test_monster(MapPoint { x, y }, type_id);
    }
    level
}

/// The room after its monsters have fought for a while, one of them gone.
fn fight() -> RuntimeLevel {
    let mut level = room();
    let ids: Vec<_> = level.actors().map(RuntimeActor::id).collect();
    level.noise_alert(PLAYER);
    run(&mut level, 100);
    level.damage_actor(ids[1], 200, None);
    level.remove_actor(ids[2]);
    run(&mut level, 3);
    level
}

fn run(level: &mut RuntimeLevel, tics: u32) {
    let player = SightBody { position: PLAYER, feet_z: 0.0, height: 56.0 };
    for _ in 0..tics {
        level.step_actors(Some(player));
        level.events.clear();
    }
}

fn saved(level: &RuntimeLevel) -> Value {
    to_value(level.save()).unwrap()
}

fn restore(saved: Value) -> Result<RuntimeLevel, RestoreError> {
    let saved: SavedLevel = from_value(saved).unwrap();
    let mut level = room();
    level.restore(saved)?;
    // The sectors are not saved yet, and one remembers the noise.
    level.noise_alert(PLAYER);
    Ok(level)
}

#[test]
fn a_restored_fight_goes_on_the_same() {
    let mut played = fight();
    let mut restored = restore(saved(&played)).unwrap();
    assert_eq!(saved(&restored), saved(&played));
    for _ in 0..20 {
        run(&mut played, 35);
        run(&mut restored, 35);
        assert_eq!(saved(&restored), saved(&played));
    }
    assert!(played.random_draws() > 100);
}

#[test]
fn new_actors_take_the_same_slots() {
    let mut played = fight();
    let mut restored = restore(saved(&played)).unwrap();
    let spawn = RuntimeActorSpawn {
        position: MapPoint { x: 0.0, y: 0.0 },
        feet_z: 0.0,
        radius: 20.0,
        height: 56.0,
        health: 60,
        solid: true,
    };
    let id = played.spawn_actor(spawn).unwrap();
    assert_eq!(restored.spawn_actor(spawn), Ok(id));
    assert_eq!(restored.actor(id), played.actor(id));
}

#[test]
fn restoring_replaces_the_actors_already_there() {
    let gone = MapPoint { x: 250.0, y: 100.0 };
    let mut played = room();
    let ids: Vec<_> = played.actors().map(RuntimeActor::id).collect();
    for id in ids {
        played.remove_actor(id);
    }
    assert!(room().actors_near(gone, 16.0).count() > 0);
    let restored = restore(saved(&played)).unwrap();
    assert_eq!(restored.actors().count(), 0);
    assert_eq!(restored.actors_near(gone, 16.0).count(), 0);
}

#[test]
fn damaged_actors_are_refused() {
    let good = saved(&fight());
    let refused = |path: &str, value: Value| {
        let mut bad = good.clone();
        *bad.pointer_mut(path).unwrap() = value;
        restore(bad).unwrap_err()
    };
    let slot = RestoreError::DamagedActor(0);
    assert_eq!(refused("/actors/slots/0/generation", json!(7)), slot);
    assert_eq!(refused("/actors/slots/0/actor/radius", json!(1e300)), slot);
    assert_eq!(refused("/actors/slots/0/actor/radius", json!(-1.0)), slot);
    assert_eq!(refused("/actors/free", json!([0])), slot);
    let twice = refused("/actors/free", json!([2, 2]));
    assert_eq!(twice, RestoreError::DamagedActor(2));
    let brain = refused("/brain/next", json!(1));
    assert_eq!(brain, RestoreError::DamagedBossBrain);
    let thing = refused("/actors/slots/0/actor/map_thing", json!(900));
    assert_eq!(thing, RestoreError::NotInMap { kind: "thing", index: 900 });
    let sector = refused("/actors/slots/0/actor/shot_sector", json!(9));
    assert_eq!(sector, RestoreError::NotInMap { kind: "sector", index: 9 });
}

#[test]
fn a_state_its_class_lacks_is_refused() {
    let mut bad = saved(&fight());
    *bad.pointer_mut("/actors/slots/0/actor/state/index").unwrap() = json!(99);
    let error = from_value::<SavedLevel>(bad).unwrap_err().to_string();
    assert!(error.contains("DoomImp has no state"), "{error}");
}
