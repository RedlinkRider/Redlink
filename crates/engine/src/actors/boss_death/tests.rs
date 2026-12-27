use crate::level::{ActorId, MapPoint, RuntimeLevel, SightBody};
use redlink_definitions::actors::{BossDeathEffect, boss_death_specials};

const BARON: u16 = 3003;
/// Long enough for a baron's death states to finish.
const DEATH_TICS: u32 = 35 * 5;

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

/// An open room on `map` with the given monsters.
fn boss_room(
    map: &str,
    monsters: &[(MapPoint, u16)],
) -> (RuntimeLevel, Vec<ActorId>) {
    let lines = [
        (point(-512., -512.), point(512., -512.), Some(0), None, 0),
        (point(512., -512.), point(512., 512.), Some(0), None, 0),
        (point(512., 512.), point(-512., 512.), Some(0), None, 0),
        (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
    ];
    let mut level =
        RuntimeLevel::test_level(&[(0., 128.)], &lines, point(-300., 0.));
    level.set_test_boss_deaths(boss_death_specials(map));
    let ids = monsters
        .iter()
        .map(|&(at, type_id)| level.add_test_monster(at, type_id))
        .collect();
    (level, ids)
}

/// An open room with the given barons, using E1M8's boss death special.
fn e1m8_room(barons: &[MapPoint]) -> (RuntimeLevel, Vec<ActorId>) {
    let barons: Vec<_> = barons.iter().map(|&at| (at, BARON)).collect();
    boss_room("E1M8", &barons)
}

fn player() -> Option<SightBody> {
    Some(SightBody { position: point(-300., 0.), feet_z: 0., height: 56. })
}

fn effects_after_death(
    level: &mut RuntimeLevel,
    player: Option<SightBody>,
) -> Vec<BossDeathEffect> {
    let mut effects = Vec::new();
    for _ in 0..DEATH_TICS {
        level.step_actors(player);
        effects.extend(level.take_boss_death_effects());
    }
    effects
}

#[test]
fn killing_the_last_baron_on_e1m8_lowers_the_floor() {
    let (mut level, barons) = e1m8_room(&[point(0., 0.)]);
    let [baron] = barons[..] else { panic!() };
    level.damage_actor(baron, 1000, player());
    assert_eq!(
        effects_after_death(&mut level, player()),
        [BossDeathEffect::LowerFloorToLowest { tag: 666 }]
    );
}

#[test]
fn nothing_happens_while_another_baron_lives_or_the_player_is_dead() {
    let (mut level, barons) = e1m8_room(&[point(0., 0.), point(200., 200.)]);
    let [first, _] = barons[..] else { panic!() };
    level.damage_actor(first, 1000, player());
    assert!(effects_after_death(&mut level, player()).is_empty());

    let (mut level, barons) = e1m8_room(&[point(0., 0.)]);
    let [baron] = barons[..] else { panic!() };
    level.damage_actor(baron, 1000, None);
    assert!(effects_after_death(&mut level, None).is_empty());
}

#[test]
fn map07_lowers_666_after_the_mancubi_and_raises_667_after_the_arachnotrons() {
    const MANCUBUS: u16 = 67;
    const ARACHNOTRON: u16 = 68;
    let (mut level, ids) = boss_room(
        "MAP07",
        &[(point(0., 0.), MANCUBUS), (point(200., 200.), ARACHNOTRON)],
    );
    let [mancubus, arachnotron] = ids[..] else { panic!() };
    level.damage_actor(mancubus, 1000, player());
    assert_eq!(
        effects_after_death(&mut level, player()),
        [BossDeathEffect::LowerFloorToLowest { tag: 666 }]
    );
    level.damage_actor(arachnotron, 1000, player());
    assert_eq!(
        effects_after_death(&mut level, player()),
        [BossDeathEffect::RaiseFloorByLowerTexture { tag: 667 }]
    );
}

#[test]
fn killing_the_last_commander_keen_opens_doors_tagged_666_on_any_map() {
    const COMMANDER_KEEN: u16 = 72;
    let (mut level, keens) = boss_room(
        "MAP01",
        &[(point(0., 0.), COMMANDER_KEEN), (point(200., 200.), COMMANDER_KEEN)],
    );
    let [first, second] = keens[..] else { panic!() };
    level.damage_actor(first, 1000, player());
    assert!(effects_after_death(&mut level, player()).is_empty());
    level.damage_actor(second, 1000, None);
    assert_eq!(
        effects_after_death(&mut level, None),
        [BossDeathEffect::OpenDoor { tag: 666 }]
    );
}

#[test]
fn commander_keen_hangs_from_the_ceiling_until_killed() {
    let (mut level, keens) = boss_room("MAP32", &[(point(0., 0.), 72)]);
    let [keen] = keens[..] else { panic!() };
    // The room's ceiling is 128 units up and Keen is 72 tall.
    let feet_z = |level: &RuntimeLevel| level.actor(keen).unwrap().feet_z();
    assert_eq!(feet_z(&level), 56.);
    level.damage_actor(keen, 1000, player());
    effects_after_death(&mut level, player());
    // As in the original, whose `P_KillMobj` spares only lost souls.
    assert_eq!(feet_z(&level), 0.);
}

#[test]
fn only_classic_boss_maps_have_boss_death_specials() {
    assert!(boss_death_specials("E1M7").is_empty());
    assert!(boss_death_specials("MAP08").is_empty());
    for map in ["E1M8", "e2m8", "E3M8", "E4M6", "E4M8"] {
        assert_eq!(boss_death_specials(map).len(), 1, "{map}");
    }
    assert_eq!(boss_death_specials("MAP07").len(), 2);
}

#[test]
fn sectors_a_boss_death_lowers_keep_their_walls_in_the_scene() {
    let (mut level, _) = e1m8_room(&[point(0., 0.)]);
    level.set_test_sector_tag(0, 666);
    assert_eq!(crate::movers::movable_sectors(&level), [0].into());

    let (mut level, _) = boss_room("MAP01", &[]);
    level.set_test_sector_tag(0, 666);
    assert!(crate::movers::movable_sectors(&level).is_empty());
    level.add_test_monster(point(0., 0.), 72);
    assert_eq!(crate::movers::movable_sectors(&level), [0].into());
}
