use redlink_definitions::actors::ActionFunction;
use redlink_definitions::{GameDefinitions, State, StateId};

use super::super::{PlayerWeapon, WeaponAttack, WeaponInput};
use crate::level::ActorState;
use crate::player::inventory::PlayerInventory;
use crate::player::keys::PlayerKeys;
use crate::random::GameplayRandom;
use crate::{AmmoType, WeaponType};

/// Three states in a row, which tests change, and one a jump goes to.
const FIRST: StateId = StateId(1);
const GOAL: i32 = 40;

struct Trial {
    weapon: PlayerWeapon,
    inventory: PlayerInventory,
    attacks: Vec<WeaponAttack>,
}

/// Enters the first of the states that run these action functions with their
/// arguments, all without tics, and a last one that lasts.
fn run(actions: &[(ActionFunction, &[i32])], attack: bool) -> Trial {
    let mut game = GameDefinitions::builtin().clone();
    let plain =
        |next| State { action: None, next, ..*game.state(FIRST).unwrap() };
    let last = State { tics: 10, ..plain(StateId::NULL) };
    let mut states = vec![(GOAL.unsigned_abs(), last)];
    let mut id = FIRST.0;
    for (action, arguments) in actions {
        let mut state =
            State { tics: 0, action: Some(*action), ..plain(StateId(id + 1)) };
        for (index, &value) in arguments.iter().enumerate() {
            state.arguments.set(index, value);
        }
        states.push((id, state));
        id += 1;
    }
    states.push((id, last));
    for (id, state) in states {
        game.replace_state(StateId(id), state);
    }
    let game: &'static GameDefinitions = Box::leak(Box::new(game));
    let mut inventory = PlayerInventory::new(game);
    let mut weapon = PlayerWeapon::bring_up(game, &mut inventory).unwrap();
    weapon.weapon = ActorState::at(game, weapon.weapon.class(), FIRST).unwrap();
    let mut input = WeaponInput {
        attack,
        alive: true,
        bob: 0.0,
        level_tics: 0,
        inventory: &mut inventory,
        keys: PlayerKeys::default(),
        random: &mut GameplayRandom::new_game(),
        attacks: Vec::new(),
    };
    weapon.run_entered(&mut input);
    let attacks = input.attacks;
    Trial { weapon, inventory, attacks }
}

fn jumped(trial: &Trial) -> bool {
    i64::from(trial.weapon.state().id().0) == i64::from(GOAL)
}

fn bullets(trial: &Trial) -> u16 {
    trial.inventory.ammo(AmmoType::Bullets)
}

#[test]
fn a_weapon_jumps_by_chance() {
    for (chance, expected) in [(-1, false), (0, false), (256, true)] {
        let trial =
            run(&[(ActionFunction::WeaponJump, &[GOAL, chance])], false);
        assert_eq!(jumped(&trial), expected, "{chance}");
    }
}

#[test]
fn check_ammo_jumps_only_below_the_amount() {
    // The pistol starts with 50 bullets and needs one a shot.
    for (amount, expected) in [(50, false), (51, true), (0, false)] {
        let trial = run(&[(ActionFunction::CheckAmmo, &[GOAL, amount])], false);
        assert_eq!(jumped(&trial), expected, "{amount}");
    }
    let empty = [
        (ActionFunction::ConsumeAmmo, [50].as_slice()),
        (ActionFunction::CheckAmmo, &[GOAL]),
    ];
    assert!(jumped(&run(&empty, false)));
}

#[test]
fn consume_ammo_takes_one_attack_or_an_amount_and_can_add() {
    for (arguments, left) in [
        ([].as_slice(), 49),
        (&[0], 49),
        (&[20], 30),
        (&[60], 0),
        (&[-300], 350),
    ] {
        let trial = run(&[(ActionFunction::ConsumeAmmo, arguments)], false);
        assert_eq!(bullets(&trial), left, "{arguments:?}");
    }
}

#[test]
fn refire_to_jumps_while_attack_is_held() {
    let refire = [(ActionFunction::RefireTo, [GOAL].as_slice())];
    assert!(jumped(&run(&refire, true)));
    assert!(!jumped(&run(&refire, false)));
    let empty = |arguments| {
        [
            (ActionFunction::ConsumeAmmo, [50].as_slice()),
            (ActionFunction::RefireTo, arguments),
        ]
    };
    // Without ammunition the player changes to the fist, at once as the weapon
    // is still down, unless it is left unchecked.
    let trial = run(&empty(&[GOAL]), true);
    assert!(!jumped(&trial));
    assert_eq!(trial.inventory.ready_weapon(), WeaponType::Fist);
    assert!(jumped(&run(&empty(&[GOAL, 1]), true)));
}

#[test]
fn a_row_of_states_fires_until_the_ammunition_ends() {
    let first = FIRST.0.cast_signed();
    let trial = run(
        &[
            (ActionFunction::WeaponBulletAttack, &[]),
            (ActionFunction::ConsumeAmmo, &[]),
            (ActionFunction::RefireTo, &[first]),
        ],
        true,
    );
    assert_eq!((trial.attacks.len(), bullets(&trial)), (50, 0));
}

#[test]
fn a_flash_and_a_noise_leave_the_weapon_as_it_is() {
    let mut trial = run(
        &[
            (ActionFunction::GunFlashTo, &[GOAL]),
            (ActionFunction::WeaponAlert, &[]),
        ],
        false,
    );
    let flash = trial.weapon.flash().unwrap();
    assert_eq!(i64::from(flash.id().0), i64::from(GOAL));
    assert!(!jumped(&trial) && trial.weapon.take_noise());
}
