//! What ID24 adds to patches.

use redlink_definitions::actors::{AmmoType, Id24Flag, WeaponType};
use redlink_definitions::{
    AmmoDefinition, AmmoSource, CompatibilityStandard, GameDefinitions,
    ItemPickup, Respawning, SoundId, StateId, WeaponChoice,
};

use super::{Patch, Problem, ProblemKind};

fn applied(text: &str) -> (GameDefinitions, Vec<String>) {
    let mut game = GameDefinitions::with_id24().clone();
    let problems = Patch::read(text.as_bytes()).apply(&mut game);
    (game, problems.iter().map(ToString::to_string).collect())
}

#[test]
fn things_and_frames_take_every_field() {
    let (game, problems) = applied(
        "Thing 2\n\
         ID24 Bits = NORESPAWN+SPECIALSTAYSSINGLE\n\
         Min respawn tics = 70\n\
         Respawn dice = 255\n\
         Dropped item = -1879048133\n\
         Pickup ammo type = 2\n\
         Pickup ammo category = 5\n\
         Pickup weapon type = -1879048192\n\
         Pickup item type = 0\n\
         Pickup bonus count = 12\n\
         Pickup sound = 33\n\
         Pickup message = user_found\n\
         Translation = REDDER\n\
         Self damage factor = 32768\n\
         Frame 174\n\
         Tranmap = GLASS\n\
         Thing 3\n\
         Translation = T_Magenta\n",
    );
    assert_eq!(problems, [""; 0]);
    // A letter longer than a lump name.
    let magenta = game.thing(3).unwrap().translation.unwrap();
    assert_eq!(magenta.as_str(), "T_MAGENT");
    let thing = game.thing(2).unwrap();
    assert!(thing.flags.id24.has(Id24Flag::NoRespawn));
    assert!(thing.flags.id24.has(Id24Flag::StaysInSinglePlayer));
    assert!(!thing.flags.id24.has(Id24Flag::StaysInDeathmatch));
    assert_eq!(thing.respawning, Respawning { min_tics: 70, dice: 255 });
    assert_eq!(thing.drop_item, Some(0x9000_003B));
    let pickup = ItemPickup {
        ammo: Some(2),
        ammo_category: Some(5),
        weapon: Some(0x9000_0000),
        item: Some(0),
        flash: 12,
        sound: SoundId(33),
        message: Some("USER_FOUND"),
    };
    assert_eq!(thing.pickup, pickup);
    assert_eq!(thing.translation.unwrap().as_str(), "REDDER");
    assert_eq!(thing.self_damage, 0.5);
    let state = game.state(StateId(174)).unwrap();
    assert_eq!(state.translucency.unwrap().as_str(), "GLASS");
}

#[test]
fn minus_one_takes_a_field_back() {
    let (game, problems) = applied(
        "Thing -1879048135\n\
         Pickup ammo type = -1\n\
         Pickup ammo category = -1\n\
         Thing 2\n\
         Dropped item = -1\n",
    );
    assert_eq!(problems, [""; 0]);
    assert!(!game.map_thing(0x9032).unwrap().pickup.replaces_sprite());
    assert_eq!(game.thing(2).unwrap().drop_item, None);
}

#[test]
fn malformed_fields_are_reported_and_the_rest_counts() {
    let (game, problems) = applied(
        "Thing 2\n\
         Respawn dice = often\n\
         Translation = WAYTOOLONG\n\
         Dropped item = -5\n\
         ID24 Bits = NORESPAWN+FLIES\n\
         Min respawn tics = 9\n",
    );
    let expected = [
        "line 2: `often` is not a number",
        "line 3: `WAYTOOLONG` cannot be the name of a lump of this kind",
        "line 4: there is no dropped item -5",
        "line 5: there is no flag FLIES",
    ];
    assert_eq!(problems, expected);
    let thing = game.thing(2).unwrap();
    assert!(thing.flags.id24.has(Id24Flag::NoRespawn));
    assert_eq!(thing.respawning, Respawning { min_tics: 9, dice: 4 });
}

#[test]
fn patches_can_add_strings_of_their_own() {
    let text = "[STRINGS]\n\
                USER_FOUND = You found it!\n\
                ID24_GOTFUELCAN = Glug.\n\
                GOTPIZZA = Yum.\n";
    let (game, problems) = applied(text);
    assert_eq!(problems, ["line 1: there are no strings GOTPIZZA"]);
    assert_eq!(game.common_string("USER_FOUND"), Some("You found it!"));
    assert_eq!(game.common_string("ID24_GOTFUELCAN"), Some("Glug."));
    let tank = game.common_string("ID24_GOTFUELTANK");
    assert_eq!(tank, Some("Picked up a fuel tank."));
}

#[test]
fn only_dropped_items_work_without_id24() {
    use CompatibilityStandard::{Boom, Mbf21};
    let problem_count = |standard, text: &str| {
        let mut game = GameDefinitions::builtin_for(standard);
        let problems = Patch::read(text.as_bytes()).apply(&mut game);
        let too_new = |it: &Problem| matches!(it.kind, ProblemKind::TooNew(_));
        assert!(problems.iter().all(too_new), "{text}: {problems:?}");
        problems.len()
    };
    let drop = "Thing 2\nDropped item = 77\n";
    assert_eq!(problem_count(Mbf21, drop), 0);
    assert_eq!(problem_count(Boom, drop), 1);
    let rest = "Thing 2\n\
                ID24 Bits = 1\n\
                Pickup message = GOTCLIP\n\
                Frame 174\n\
                Tranmap = GLASS\n\
                Ammo 1\n\
                Box ammo = 9\n";
    assert_eq!(problem_count(Mbf21, rest), 4);
}

#[test]
fn ammunition_takes_every_field() {
    let (game, problems) = applied(
        "Ammo 1\n\
         Initial ammo = 1\n\
         Max ammo = 2\n\
         Max upgraded ammo = 3\n\
         Per ammo = 4\n\
         Box ammo = 5\n\
         Backpack ammo = 6\n\
         Weapon ammo = 7\n\
         Dropped ammo = 8\n\
         Dropped box ammo = 9\n\
         Dropped backpack ammo = 10\n\
         Dropped weapon ammo = 11\n\
         Deathmatch weapon ammo = 12\n\
         Skill 1 multiplier = 98304\n\
         Skill 5 multiplier = -1\n",
    );
    assert_eq!(problems, [""; 0]);
    let expected = AmmoDefinition {
        initial: 1,
        max: 2,
        max_upgraded: Some(3),
        per_clip: 4,
        box_amount: Some(5),
        backpack_amount: Some(6),
        weapon_amount: Some(7),
        dropped_clip: Some(8),
        dropped_box: Some(9),
        dropped_backpack: Some(10),
        dropped_weapon: Some(11),
        deathmatch_weapon: Some(12),
        skill_factors: [0x1_8000, 0x1_0000, 0x1_0000, 0x1_0000, 0],
    };
    assert_eq!(game.ammo(AmmoType::Shells), expected);
}

#[test]
fn the_original_fields_alone_bring_back_its_arithmetic() {
    let first = "Ammo 0\nBox ammo = 7\nPer ammo = 3\nAmmo 0\n";
    let box_after = |text: &str| {
        let (game, problems) = applied(&format!("{first}{text}"));
        assert_eq!(problems, [""; 0]);
        game.ammo(AmmoType::Bullets).amount(AmmoSource::Box, false)
    };
    assert_eq!(box_after("Per ammo = 4\n"), 20);
    assert_eq!(box_after("Max ammo = 90\n"), 15);
    assert_eq!(box_after("Per ammo = 4\nInitial ammo = 9\n"), 7);
}

#[test]
fn patches_change_the_new_weapons_and_their_fuel() {
    let text = "Weapon -1879048192\n\
                Ammo per shot = 3\n\
                Ammo type = -1\n\
                Weapon 3\n\
                Ammo type = -1879048192\n\
                Ammo -1879048192\n\
                Max ammo = 90\n";
    let (game, problems) = applied(text);
    assert_eq!(problems, [""; 0]);
    let incinerator = game.weapon(WeaponType::Incinerator);
    assert_eq!(incinerator.ammo_per_shot, Some(3));
    assert_eq!(incinerator.ammo_type, None);
    let chaingun = game.weapon(WeaponType::Chaingun);
    assert_eq!(chaingun.ammo_type, Some(AmmoType::Fuel));
    assert_eq!(game.ammo(AmmoType::Fuel).max, 90);

    let mut older = GameDefinitions::builtin_for(CompatibilityStandard::Mbf21);
    let problems = Patch::read(text.as_bytes()).apply(&mut older);
    assert_eq!(problems.len(), 3);
    assert_eq!(older.weapon(WeaponType::Incinerator), Default::default());
}

#[test]
fn weapons_take_every_field() {
    let (game, problems) = applied(
        "Weapon 4\n\
         Slot = 3\n\
         Slot Priority = 5\n\
         Switch Priority = 11\n\
         Initial Owned = 1\n\
         Carousel icon = SMMINE\n\
         Allow switch with owned weapon = 7\n\
         No switch with owned weapon = -1879048192\n\
         Allow switch with owned item = 18\n\
         No switch with owned item = 7\n",
    );
    assert_eq!(problems, [""; 0]);
    let expected = WeaponChoice {
        slot: 3,
        slot_priority: 5,
        switch_priority: 11,
        initial_owned: true,
        initial_raised: false,
        icon: "SMMINE".parse().unwrap(),
        barred_by_weapon: Some(0x9000_0000),
        allowed_by_weapon: Some(7),
        barred_by_item: Some(7),
        allowed_by_item: Some(18),
    };
    assert_eq!(game.weapon(WeaponType::RocketLauncher).choice, expected);
}

#[test]
fn a_game_starts_with_one_weapon_in_hand() {
    let two = "Weapon 3\nInitial Owned = 1\nInitial Raised = 1\n";
    let expected =
        "line 3: the player must start with exactly one weapon in hand";
    assert_eq!(applied(two).1, [expected]);
    let one = format!("{two}Weapon 1\nInitial Raised = 0\n");
    assert_eq!(applied(&one).1, [""; 0]);
}

#[test]
fn patches_can_add_weapons_and_ammunition() {
    let text = "Weapon 100\n\
                Ammo type = 200\n\
                Slot = 4\n\
                Ammo 200\n\
                Max ammo = 40\n\
                Per ammo = 4\n\
                Thing 2\n\
                Pickup weapon type = 100\n";
    let (game, problems) = applied(text);
    assert_eq!(problems, [""; 0]);
    let weapon = game.weapon_numbered(100).unwrap();
    let kind = game.ammo_numbered(200).unwrap();
    assert_eq!(game.weapon(weapon).ammo_type, Some(kind));
    assert_eq!(game.weapon(weapon).choice.slot, 4);
    assert_eq!(game.ammo(kind).amount(AmmoSource::Weapon, false), 8);

    // A second patch changes the same weapon.
    let mut changed = game.clone();
    let second = Patch::read(b"Weapon 100\nSlot = 5\n");
    assert_eq!(second.apply(&mut changed), []);
    assert_eq!(changed.weapon(weapon).choice.slot, 5);

    let mut older = GameDefinitions::builtin_for(CompatibilityStandard::Mbf21);
    let problems = Patch::read(text.as_bytes()).apply(&mut older);
    let first = problems.first().map(ToString::to_string);
    assert_eq!(first.as_deref(), Some("line 1: there is no weapon 100"));
}

#[test]
fn there_is_room_for_64_weapons_and_32_kinds_of_ammunition() {
    let blocks = |name: &str, count: u32| -> String {
        (100..100 + count).map(|it| format!("{name} {it}\n")).collect()
    };
    let (game, problems) = applied(&blocks("Weapon", 53));
    assert_eq!((game.weapon_types().count(), problems.len()), (64, 0));
    let (_, problems) = applied(&blocks("Weapon", 54));
    assert_eq!(problems, ["line 54: there are too many weapons"]);
    let (game, problems) = applied(&blocks("Ammo", 27));
    assert_eq!((game.ammo_types().count(), problems.len()), (32, 0));
    let (_, problems) = applied(&blocks("Ammo", 28));
    assert_eq!(problems, ["line 28: there are too many kinds of ammunition"]);
    // The original's number for none.
    assert_eq!(applied("Ammo 5\n").1, ["line 1: there is no ammo 5"]);
}
