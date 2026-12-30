//! What ID24 adds to patches.

use redlink_definitions::actors::Id24Flag;
use redlink_definitions::{
    CompatibilityStandard, GameDefinitions, ItemPickup, Respawning, SoundId,
    StateId,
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
         Tranmap = GLASS\n",
    );
    assert_eq!(problems, [""; 0]);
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
                Tranmap = GLASS\n";
    assert_eq!(problem_count(Mbf21, rest), 3);
}
