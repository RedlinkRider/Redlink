use crate::SimulationRate;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::level::{ActorId, MapPoint, RuntimeLevel, SightBody};
use crate::movers::{SectorMovers, movable_sectors};
use redlink_definitions::actors::{BossDeathEffect, boss_death_specials};
use redlink_definitions::{Boss, BossAction};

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
    assert_eq!(movable_sectors(&level), [0].into());

    let (mut level, _) = boss_room("MAP01", &[]);
    level.set_test_sector_tag(0, 666);
    assert!(movable_sectors(&level).is_empty());
    level.add_test_monster(point(0., 0.), 72);
    assert_eq!(movable_sectors(&level), [0].into());
}

/// The special that lowers floors to the lowest one around.
const LOWER_FLOOR: u16 = 23;
const EXIT: u16 = 11;

const fn action(boss: Boss, special: u16, tag: u16) -> BossAction {
    BossAction { boss, special, tag }
}

/// The specials and tags of the boss actions due after a death.
fn actions_after_death(
    level: &mut RuntimeLevel,
    player: Option<SightBody>,
) -> Vec<[i32; 2]> {
    let mut actions = Vec::new();
    for _ in 0..DEATH_TICS {
        level.step_actors(player);
        let due = level.take_line_effects();
        actions.extend(due.into_iter().map(|(_, it)| [it.raw, it.tag]));
        assert!(level.take_boss_death_effects().is_empty());
    }
    actions
}

#[test]
fn a_wads_boss_action_waits_for_the_last_of_its_thing() {
    const DEMON: u16 = 3002;
    const CYBERDEMON: u16 = 16;
    let monsters = [
        (point(0., 0.), CYBERDEMON),
        (point(300., 300.), CYBERDEMON),
        (point(-300., 300.), DEMON),
    ];
    let actions = [
        action(Boss::Thing(22), LOWER_FLOOR, 7),
        action(Boss::EditorNumber(CYBERDEMON), EXIT, 0),
        action(Boss::Thing(16), LOWER_FLOOR, 8),
    ];
    let (mut level, ids) = boss_room("MAP01", &monsters);
    level.set_boss_actions("MAP01", &actions);
    let [first, last, _] = ids[..] else { panic!() };
    level.damage_actor(first, 10_000, player());
    assert!(actions_after_death(&mut level, player()).is_empty());
    level.damage_actor(last, 10_000, player());
    assert_eq!(actions_after_death(&mut level, player()), [[23, 7], [11, 0]]);

    // A dead player wins nothing.
    let (mut level, ids) = boss_room("MAP01", &monsters[..1]);
    level.set_boss_actions("MAP01", &actions);
    level.damage_actor(ids[0], 10_000, None);
    assert!(actions_after_death(&mut level, None).is_empty());
}

#[test]
fn boss_actions_that_cannot_work_are_left_out() {
    let boom = CompatibilityProfile::new(GameFamily::Doom, CompatLevel::Boom);
    let kept_by = |profile, special, tag| {
        let (mut level, _) = boss_room("MAP01", &[]);
        level.set_test_profile(profile);
        let action = action(Boss::Thing(22), special, tag);
        level.set_boss_actions("MAP01", &[action]);
        level.boss_actions == [action]
    };
    let kept = |special, tag| kept_by(boom, special, tag);
    let id24 = CompatibilityProfile::new(GameFamily::Doom, CompatLevel::Id24);
    assert!(kept_by(id24, 2070, 0) && !kept(2070, 0));
    // Used, crossed and generalized lines work.
    for special in [LOWER_FLOOR, 38, 24_792] {
        assert!(kept(special, 5), "{special}");
        assert!(!kept(special, 0), "{special}");
    }
    for exit in [EXIT, 51, 52, 124] {
        assert!(kept(exit, 0), "{exit}");
    }
    // Nothing, a door that is shot, a teleport and a blue door.
    for special in [0, 46, 97, 133] {
        assert!(!kept(special, 5), "{special}");
    }
}

#[test]
fn a_boss_action_moves_its_sectors_and_leaves_the_first_line_alone() {
    let (mut level, _) = boss_room("MAP01", &[]);
    level.set_test_sector_tag(0, 5);
    assert!(movable_sectors(&level).is_empty());
    let boss = action(Boss::Thing(22), LOWER_FLOOR, 5);
    level.set_boss_actions("MAP01", &[boss]);
    assert_eq!(movable_sectors(&level), [0].into());

    let exit = action(Boss::Thing(22), EXIT, 0);
    let monster = level.add_test_monster(point(0., 0.), 16);
    let first = level.line(0).cloned();
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    movers.run_line_effect(&mut level, monster, boss.into(), player());
    assert_eq!(movers.active_count(), 1);
    movers.run_line_effect(&mut level, monster, exit.into(), player());
    assert!(movers.is_exit_requested());
    assert_eq!(level.line(0).cloned(), first);
}
