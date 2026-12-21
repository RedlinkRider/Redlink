//! The shot actions 24, 46 and 47, from the trigger of a weapon to the
//! moving sector and the switch.

use redlink_definitions::SoundEffect;
use redlink_resources::MapNodeChild;

use super::*;

/// The room's east wall, which the player faces.
const WALL: usize = 0;
/// A line across the room, open on both sides, with its front to the west.
const OPENING: usize = 1;
const TARGET: usize = 1;
const TAG: i32 = 5;

/// A shot action and what it does to its tagged sector.
struct ShotAction {
    special: i32,
    once: bool,
    /// Floor and ceiling of the tagged sector before and after.
    before: (f64, f64),
    after: (f64, f64),
}

/// The room's floor is at 0 and its ceiling at 128. 24 raises the floor to
/// the lowest ceiling, 46 opens a door to 4 below it and 47 raises the floor
/// to the next higher one.
const ACTIONS: [ShotAction; 3] = [
    ShotAction {
        special: 24,
        once: true,
        before: (-16., 40.),
        after: (40., 40.),
    },
    ShotAction {
        special: 46,
        once: false,
        before: (0., 0.),
        after: (0., 124.),
    },
    ShotAction {
        special: 47,
        once: true,
        before: (-16., 40.),
        after: (0., 40.),
    },
];

/// A room from x = 0 to 300 with the tagged sector west of it. The player
/// stands at `player_x`, facing east. `line` carries the action and shows a
/// switch texture.
fn shooting_range(action: &ShotAction, line: usize, player_x: f64) -> World {
    let lines = [
        (point(300., 128.), point(300., -128.), Some(0), None, 0),
        (point(200., 128.), point(200., -128.), Some(0), Some(0), 4),
        (point(300., -128.), point(0., -128.), Some(0), None, 0),
        (point(0., 128.), point(300., 128.), Some(0), None, 0),
        (point(0., -128.), point(0., 128.), Some(0), Some(TARGET), 4),
        (point(0., -128.), point(-64., -128.), Some(TARGET), None, 0),
        (point(-64., -128.), point(-64., 128.), Some(TARGET), None, 0),
        (point(-64., 128.), point(0., 128.), Some(TARGET), None, 0),
    ];
    let mut level = RuntimeLevel::test_level_with_bsp(
        &[(0., 128.), action.before],
        &lines,
        &[(
            point(0., 0.),
            point(0., 1.),
            MapNodeChild::Subsector(0),
            MapNodeChild::Subsector(1),
        )],
        &[0, TARGET],
        point(player_x, 0.),
    );
    level.set_test_sector_tag(TARGET, TAG);
    level.set_test_line_tag(line, TAG);
    level.set_test_line_special(line, action.special);
    level.set_test_switch_texture(line);
    let body = PlayerBody::spawn(&level).unwrap();
    World::new(level, body)
}

/// Runs one tic with the player standing still and returns its sounds.
fn tic(world: &mut World) -> Vec<SoundEffect> {
    world.advance(
        PlayerCommand::default(),
        false,
        SimulationRate::DEFAULT.step_seconds(),
    );
    world.level.take_sound_events().map(|event| event.effect).collect()
}

/// Runs tics until one plays `effect` and returns that tic's sounds.
fn run_until(world: &mut World, effect: SoundEffect) -> Vec<SoundEffect> {
    (0..350)
        .map(|_| tic(world))
        .find(|sounds| sounds.contains(&effect))
        .unwrap_or_else(|| panic!("no {effect:?}"))
}

/// Attacks once and returns the sounds of the tic that made `effect`.
fn attack(world: &mut World, effect: SoundEffect) -> Vec<SoundEffect> {
    world.body.hold_attack(true);
    let sounds = run_until(world, effect);
    world.body.hold_attack(false);
    sounds
}

fn target(world: &World) -> (f64, f64) {
    let sector = world.level.sectors().nth(TARGET).unwrap();
    (sector.floor_height, sector.ceiling_height)
}

fn is_special(world: &World, line: usize) -> bool {
    world.level.line(line).unwrap().special.is_special()
}

fn assert_triggered(world: &World, line: usize, action: &ShotAction) {
    let special = action.special;
    assert_eq!(world.movers.active_count(), 1, "{special}");
    assert!(world.movers.switch_toggled(line), "{special}");
    assert_eq!(is_special(world, line), !action.once, "{special}");
}

fn assert_untouched(world: &World, line: usize, action: &ShotAction) {
    let special = action.special;
    assert_eq!(world.movers.active_count(), 0, "{special}");
    assert!(!world.movers.switch_toggled(line), "{special}");
    assert!(is_special(world, line), "{special}");
    assert_eq!(target(world), action.before, "{special}");
}

#[test]
fn a_pistol_shot_presses_the_switch_and_moves_the_tagged_sector() {
    for action in &ACTIONS {
        let special = action.special;
        let mut world = shooting_range(action, WALL, 100.);
        let sounds = attack(&mut world, SoundEffect::Pistol);
        assert!(sounds.contains(&SoundEffect::Switch), "{special}");
        assert_triggered(&world, WALL, action);

        // A repeatable switch clicks back after a second; the others stay.
        let resets: Vec<u32> = (1..=200)
            .filter(|_| tic(&mut world).contains(&SoundEffect::Switch))
            .collect();
        let expected: &[u32] = if action.once { &[] } else { &[34] };
        assert_eq!(resets, expected, "{special}");
        assert_eq!(world.movers.switch_toggled(WALL), action.once);
        assert_eq!(target(&world), action.after, "{special}");
        assert_eq!(world.movers.active_count(), 0, "{special}");
    }
}

#[test]
fn bullets_and_melee_trigger_a_shot_action_and_a_missile_does_not() {
    // Slot, sound of the attack, and the player's distance from the wall.
    let weapons = [
        (1, SoundEffect::SawMiss, 40.),
        (3, SoundEffect::SuperShotgun, 200.),
        (4, SoundEffect::Pistol, 200.),
    ];
    for action in &ACTIONS {
        for (slot, effect, distance) in weapons {
            let mut world = shooting_range(action, WALL, 300. - distance);
            world.body.give_all_weapons(false);
            world.body.select_weapon_slot(slot);
            let sounds = attack(&mut world, effect);
            // Each pellet swaps the texture of a repeatable switch again, so
            // its final look says nothing here.
            assert!(sounds.contains(&SoundEffect::Switch), "{effect:?}");
            assert_eq!(world.movers.active_count(), 1, "{effect:?}");
            assert_eq!(is_special(&world, WALL), !action.once);
        }

        // The fist reaches only a wall close to the player.
        for (distance, reaches) in [(40., true), (100., false)] {
            let mut world = shooting_range(action, WALL, 300. - distance);
            world.body.select_weapon_slot(1);
            world.body.hold_attack(true);
            let sounds: Vec<_> =
                (0..70).flat_map(|_| tic(&mut world)).collect();
            assert_eq!(sounds.contains(&SoundEffect::Switch), reaches);
            assert_eq!(target(&world) != action.before, reaches);
        }

        let mut world = shooting_range(action, WALL, 100.);
        world.body.give_all_weapons(false);
        world.body.select_weapon_slot(5);
        attack(&mut world, SoundEffect::Monster("DSRLAUNC"));
        run_until(&mut world, SoundEffect::Monster("DSBAREXP"));
        assert_untouched(&world, WALL, action);
    }
}

#[test]
fn a_shot_triggers_an_open_line_from_either_side() {
    for action in &ACTIONS {
        for from_back in [false, true] {
            let mut world = shooting_range(action, OPENING, 100.);
            if from_back {
                world.level.flip_test_line(OPENING);
            }
            attack(&mut world, SoundEffect::Pistol);
            assert_triggered(&world, OPENING, action);
        }
    }
}

#[test]
fn a_line_without_a_switch_texture_moves_the_sector_silently() {
    for action in &ACTIONS {
        // The opening shows the switch; the wall behind it has the action.
        let mut world = shooting_range(action, OPENING, 100.);
        world.level.set_test_line_special(OPENING, 0);
        world.level.set_test_line_special(WALL, action.special);
        world.level.set_test_line_tag(WALL, TAG);
        let mut sounds = attack(&mut world, SoundEffect::Pistol);
        assert_eq!(world.movers.active_count(), 1);
        assert_eq!(is_special(&world, WALL), !action.once);
        for _ in 0..200 {
            assert!(!world.movers.switch_toggled(WALL));
            sounds.extend(tic(&mut world));
        }
        assert!(!sounds.contains(&SoundEffect::Switch));
        assert_eq!(target(&world), action.after);
    }
}

#[test]
fn an_actor_in_the_way_stops_the_shot() {
    for action in &ACTIONS {
        let mut world = shooting_range(action, WALL, 100.);
        world.level.add_test_monster(point(200., 0.), DEMON);
        attack(&mut world, SoundEffect::Pistol);
        assert_untouched(&world, WALL, action);
    }
}

#[test]
fn a_monster_triggers_only_the_door() {
    for action in &ACTIONS {
        let mut world = shooting_range(action, OPENING, 260.);
        let zombieman = world.level.add_test_monster(point(40., 0.), ZOMBIEMAN);
        run_until(&mut world, SoundEffect::Monster("DSPISTOL"));
        // It fired across the line.
        assert!(world.level.actor(zombieman).unwrap().position().x < 200.);
        if action.special == 46 {
            assert_triggered(&world, OPENING, action);
        } else {
            assert_untouched(&world, OPENING, action);
        }
    }
}
