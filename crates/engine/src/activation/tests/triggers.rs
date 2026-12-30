//! Crossing, shooting and monster use under Boom rules.

use super::*;
use crate::LineCrossing;
use crate::level::LineEffect;
use redlink_definitions::actors::ActionFunction;

/// Generalized doors at normal speed that open and stay.
const WALK_ONCE_DOOR: i32 = 0x3C00 | 0x28;
const WALK_MANY_DOOR: i32 = WALK_ONCE_DOOR | 1;
const GUN_ONCE_DOOR: i32 = WALK_ONCE_DOOR | 4;
const PUSH_ONCE_DOOR: i32 = WALK_ONCE_DOOR | 6;
/// Lets monsters activate a generalized door.
const MONSTERS: i32 = 0x80;
/// A generalized door that needs the red card and opens when crossed.
const LOCKED_WALK_DOOR: i32 = 0x3800 | 0x28 | (1 << 6);
const TWO_SIDED: u32 = 0x0004;
const SECRET: u32 = 0x0020;

/// The corridor with a closed door tagged 5 and `special` on the west wall.
fn boom_corridor(special: i32) -> (RuntimeLevel, SectorMovers) {
    let mut level = corridor(0., p(-40., 0.), &[]);
    level.set_test_profile(CompatibilityProfile::new(
        GameFamily::Doom,
        CompatLevel::Boom,
    ));
    level.set_test_sector_tag(DOOR, 5);
    level.set_test_line_tag(WEST_WALL, 5);
    level.set_test_line_special(WEST_WALL, special);
    let movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    (level, movers)
}

fn remaining_special(level: &RuntimeLevel) -> i32 {
    level.line(WEST_WALL).unwrap().special.raw
}

const CROSSING: LineCrossing =
    LineCrossing { line: WEST_WALL, from_front: false };

#[test]
fn generalized_walk_over_doors_open_from_either_side() {
    for (special, remaining) in
        [(WALK_ONCE_DOOR, 0), (WALK_MANY_DOOR, WALK_MANY_DOOR)]
    {
        let (mut level, mut movers) = boom_corridor(special);
        assert_eq!(movable_sectors(&level), [DOOR].into());
        movers.cross_line(&mut level, CROSSING);
        assert_eq!(movers.active_count(), 1);
        assert_eq!(remaining_special(&level), remaining);
    }
}

#[test]
fn a_once_only_line_stays_until_it_starts_something() {
    // 2 is Doom's own walk-once door; Boom keeps it too.
    for special in [WALK_ONCE_DOOR, 2] {
        let (mut level, mut movers) = boom_corridor(special);
        level.set_test_line_tag(WEST_WALL, 9);
        movers.cross_line(&mut level, CROSSING);
        assert_eq!(remaining_special(&level), special);
        level.set_test_line_tag(WEST_WALL, 5);
        movers.cross_line(&mut level, CROSSING);
        assert_eq!(remaining_special(&level), 0);
    }
}

#[test]
fn stopping_a_platform_uses_up_its_line() {
    let (mut level, mut movers) = boom_corridor(54);
    movers.cross_line(&mut level, CROSSING);
    assert_eq!(remaining_special(&level), 0);
}

#[test]
fn shots_open_generalized_doors_and_press_only_a_switch_that_did() {
    let (mut level, mut movers) = boom_corridor(GUN_ONCE_DOOR);
    level.set_test_switch_texture(WEST_WALL);
    let player = PlayerBody::spawn(&level).unwrap();
    level.set_test_line_tag(WEST_WALL, 9);
    assert!(movers.shoot_line(
        &mut level,
        LineCrossing::at_front(WEST_WALL),
        Some(&player)
    ));
    assert!(!movers.switch_toggled(WEST_WALL));
    assert_eq!(remaining_special(&level), GUN_ONCE_DOOR);
    level.set_test_line_tag(WEST_WALL, 5);
    // The door does not admit monsters.
    assert!(!movers.shoot_line(
        &mut level,
        LineCrossing::at_front(WEST_WALL),
        None
    ));
    assert!(movers.shoot_line(
        &mut level,
        LineCrossing::at_front(WEST_WALL),
        Some(&player)
    ));
    assert!(movers.switch_toggled(WEST_WALL));
    assert_eq!(remaining_special(&level), 0);
    assert_eq!(movers.active_count(), 1);
}

#[test]
fn locked_walk_over_doors_ask_for_their_key() {
    let (mut level, mut movers) = boom_corridor(LOCKED_WALK_DOOR);
    movers.cross_line(&mut level, CROSSING);
    let lock = KeyLock::Color { color: KeyColor::Red, item: KeyItem::Card };
    assert_eq!(movers.take_refused_lock(), Some(lock));
    assert_eq!(movers.take_refused_lock(), None);
    assert_eq!(remaining_special(&level), LOCKED_WALK_DOOR);
    // A monster is refused without a word.
    movers.cross_line_by(&mut level, CROSSING, None);
    assert_eq!(movers.take_refused_lock(), None);

    level.set_test_key(p(-40., 0.), 13);
    let mut body = PlayerBody::spawn(&level).unwrap();
    body.run_tics_with_crossings(
        &mut level,
        PlayerCommand { forward: 0.1, ..Default::default() },
        1,
        |_, _, _| std::ops::ControlFlow::Continue(()),
    );
    assert!(body.has_keys_for(lock));
    movers.cross_line_by(&mut level, CROSSING, Some(&body));
    assert_eq!(movers.active_count(), 1);
    assert_eq!(remaining_special(&level), 0);
}

#[test]
fn a_dead_player_crosses_an_exit_unless_the_rules_are_mbfs() {
    /// Exits when crossed.
    const WALK_EXIT: i32 = 52;
    for (rules, dead, exits) in [
        (CompatLevel::Doom19, true, true),
        (CompatLevel::Boom, true, true),
        (CompatLevel::Mbf, true, false),
        (CompatLevel::Mbf, false, true),
        (CompatLevel::Mbf21, true, true),
    ] {
        let (mut level, mut movers) = boom_corridor(WALK_EXIT);
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            rules,
        ));
        let mut body = PlayerBody::spawn(&level).unwrap();
        if dead {
            body.apply_damage(10_000);
        }
        movers.cross_line_by(&mut level, CROSSING, Some(&body));
        assert_eq!(movers.is_exit_requested(), exits, "{rules:?} {dead}");
    }
}

#[test]
fn monsters_cross_generalized_doors_that_admit_them_unless_secret() {
    for (special, flags, opens) in [
        (WALK_ONCE_DOOR, 0, false),
        (WALK_ONCE_DOOR | MONSTERS, 0, true),
        (WALK_ONCE_DOOR | MONSTERS, SECRET, false),
    ] {
        let (mut level, mut movers) = boom_corridor(special);
        level.set_test_line_flags(WEST_WALL, flags);
        movers.cross_line_by(&mut level, CROSSING, None);
        assert_eq!(movers.active_count(), usize::from(opens));
    }
}

#[test]
fn a_monster_walking_into_a_generalized_push_door_opens_it_once() {
    let mut level = corridor(40., p(100., 0.), &[]);
    level.set_test_profile(CompatibilityProfile::new(
        GameFamily::Doom,
        CompatLevel::Boom,
    ));
    let special = PUSH_ONCE_DOOR | MONSTERS;
    level.set_test_line_special(WEST_DOOR_LINE, special);
    level.set_test_line_flags(WEST_DOOR_LINE, TWO_SIDED);
    level.set_test_line_flags(EAST_DOOR_LINE, TWO_SIDED);
    let mut body = PlayerBody::spawn(&level).unwrap();
    level.add_test_monster(p(-64., 0.), 3004);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    run_steps(&mut movers, &mut level, Some(&mut body), 140);
    assert_eq!(door_ceiling(&level), DOOR_OPEN_HEIGHT);
    assert_eq!(level.line(WEST_DOOR_LINE).unwrap().special.raw, 0);
}

#[test]
fn a_flagged_line_passes_the_use_on_to_the_lines_behind_it() {
    const NEAR_LINE: usize = 10;
    const PASS_USE: u32 = 0x0200;
    const LIGHT_SWITCH: i32 = 138;
    for (rules, flags, works) in [
        (CompatLevel::Boom, TWO_SIDED | PASS_USE, true),
        (CompatLevel::Boom, TWO_SIDED, false),
        (CompatLevel::Doom19, TWO_SIDED | PASS_USE, false),
    ] {
        // A line across room A, between the player and the west wall.
        let near =
            (p(-110., -32.), p(-110., 32.), Some(ROOM_A), Some(ROOM_A), 0);
        let mut level = corridor(0., p(-40., 0.), &[near]);
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            rules,
        ));
        level.set_test_line_flags(NEAR_LINE, flags);
        level.set_test_line_special(NEAR_LINE, LIGHT_SWITCH);
        level.set_test_line_tag(NEAR_LINE, 9);
        level.set_test_sector_tag(DOOR, 5);
        let mut body = facing_switch(&mut level, SWITCH_OPEN_STAY, 5);
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        let outcome = movers.use_line(&mut level, &mut body);
        assert_eq!(
            outcome,
            UseOutcome::LightActionTriggered { line: NEAR_LINE }
        );
        assert_eq!(movers.active_count(), usize::from(works), "{rules:?}");
    }
}

#[test]
fn a_state_acts_as_a_line_that_is_used_or_crossed() {
    const MONSTERS_ONLY_TELEPORT: i32 = 126;
    const USE_ONCE_DOOR: i32 = 103;
    let effect = |raw| LineEffect { raw, tag: 5 };
    let (mut level, _) = boom_corridor(0);
    let id = level.add_test_monster(p(-40., 0.), 3004);
    let first = level.line(0).unwrap().clone();
    for (raw, opens) in [
        (WALK_ONCE_DOOR, true),
        (USE_ONCE_DOOR, true),
        (GUN_ONCE_DOOR, false),
        (LOCKED_WALK_DOOR, false),
        (MONSTERS_ONLY_TELEPORT, false),
        (0, false),
    ] {
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        // Also a special that a line loses works each time.
        level.queue_line_effect(id, effect(raw));
        movers.tic(&mut level, None);
        assert_eq!(movers.active_count(), usize::from(opens), "{raw}");
    }
    assert_eq!(level.line(0), Some(&first));

    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    movers.run_line_effect(&mut level, id, effect(52), None);
    assert!(movers.is_exit_requested());
}

#[test]
fn the_sectors_a_state_can_move_count_as_movable() {
    let (mut level, _) = boom_corridor(0);
    level.set_test_line_special(WEST_DOOR_LINE, 0);
    level.set_test_line_special(EAST_DOOR_LINE, 0);
    assert!(movable_sectors(&level).is_empty());
    level.patch_test_definitions(|game| {
        let id = redlink_definitions::StateId(174);
        let state = *game.state(id).unwrap();
        let action = Some(ActionFunction::LineEffect);
        let misc = [WALK_ONCE_DOOR, 5];
        let state = redlink_definitions::State { action, misc, ..state };
        game.replace_state(id, state);
    });
    assert_eq!(movable_sectors(&level), [DOOR].into());
}
