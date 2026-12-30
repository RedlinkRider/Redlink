use redlink_definitions::{
    CompatibilityStandard, GameDefinitions, SpriteId, StateId,
};

use super::*;
use crate::dehacked::Patch;

fn health(store: &ResourceStore, editor_number: u16) -> Option<i32> {
    let thing = store.game_definitions().map_thing(editor_number)?;
    Some(thing.health)
}

#[test]
fn lumps_apply_in_mount_order_and_files_after_them() {
    let mut store = ResourceStore::new();
    store.mount_patch_bytes("first.deh", "Thing 2\nHit points = 7\n");
    let lumps: [(&str, &[u8]); 2] = [
        ("DEHACKED", b"Thing 2\nHit points = 1\nThing 3\nHit points = 1\n"),
        ("DEHACKED", b"Thing 3\nHit points = 2\nThing 12\nHit points = 2\n"),
    ];
    store.mount_wad_bytes("one.wad", wad(&lumps)).unwrap();
    // The definitions already in use don't change; the next call has more.
    let before = store.game_definitions();
    let lumps: [(&str, &[u8]); 1] =
        [("DEHACKED", b"Thing 2\nHit points = 3\nThing 12\nHit points = 3\n")];
    store.mount_wad_bytes("two.wad", wad(&lumps)).unwrap();

    assert_eq!(health(&store, 3004), Some(7));
    assert_eq!(health(&store, 9), Some(2));
    assert_eq!(health(&store, 3001), Some(3));
    assert_eq!(before.map_thing(3001).map(|it| it.health), Some(2));

    store.mount_patch_bytes("second.deh", "Thing 2\nHit points = 8\n");
    assert_eq!(health(&store, 3004), Some(8));
}

#[test]
fn pointers_ignore_what_an_earlier_patch_did() {
    let mut store = ResourceStore::new();
    store.mount_patch_bytes("a.deh", "Pointer 1 (Frame 174)\nCodep Frame = 0");
    store
        .mount_patch_bytes("b.deh", "Pointer 1 (Frame 442)\nCodep Frame = 174");
    let game = store.game_definitions();
    let action = |state| game.state(StateId(state)).unwrap().action;
    assert_eq!(action(174), None);
    assert!(action(442).is_some());
}

#[test]
fn a_patch_file_that_cannot_be_read_is_an_error() {
    let error = ResourceStore::new().mount_patch_path("/no/such.deh");
    let text = error.unwrap_err().to_string();
    assert!(text.starts_with("could not read `/no/such.deh`"), "{text}");
}

#[test]
fn patch_files_include_others_where_they_say_so() {
    let folder = std::env::temp_dir()
        .join(format!("redlink-include-test-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let write = |name: &str, text: &str| {
        std::fs::write(folder.join(name), text).unwrap();
    };
    write(
        "outer.deh",
        "Thing 2\nHit points = 1\nThing 3\nHit points = 1\n\
         INCLUDE NOTEXT inner.deh\n\
         include missing.deh\n\
         Thing 3\nHit points = 3\n",
    );
    write(
        "inner.deh",
        "Thing 2\nHit points = 2\nThing 3\nHit points = 2\n\
         Text 4 4\nTROOFROG\n\
         [STRINGS]\nGOTARMOR = A coat.\n\
         INCLUDE outer.deh\n",
    );
    let mounted = || {
        let mut store = ResourceStore::new();
        store.mount_patch_path(folder.join("outer.deh")).unwrap();
        store
    };
    let store = mounted();
    let checksum = |store: &ResourceStore| {
        store.mounted_patches().next().unwrap().md5.to_owned()
    };
    let game = store.game_definitions();
    let (zombie, sergeant) = (health(&store, 3004), health(&store, 9));
    let first = checksum(&store);
    write("inner.deh", "Thing 2\nHit points = 5\n");
    let second = checksum(&mounted());
    std::fs::remove_dir_all(&folder).unwrap();

    assert_eq!((zombie, sergeant), (Some(2), Some(3)));
    assert_eq!(game.sprite(SpriteId(0)), Some("TROO"));
    assert_eq!(game.common_string("GOTARMOR"), Some("A coat."));
    // Saved games notice when an included file is another one.
    assert_ne!(first, second);
}

#[test]
fn a_patch_in_a_wad_cannot_include_files() {
    let mut game = GameDefinitions::builtin().clone();
    let patch = Patch::read(b"INCLUDE other.deh\nThing 2\nHit points = 3\n");
    let problems = patch.apply(&mut game);
    let problems: Vec<_> = problems.iter().map(ToString::to_string).collect();
    let expected = "line 1: `other.deh` is left out, as only patch files can \
                    include others";
    assert_eq!(problems, [expected]);
    assert_eq!(game.map_thing(3004).unwrap().health, 3);
}

/// One change for every kind of content that MBF added.
const MBF_ADDITIONS: [&str; 19] = [
    "Thing 2\nBits = 0x10000006",
    "Thing 2\nBits = SOLID+SHOOTABLE+BOUNCES",
    "Thing 2\nBits = SOLID+SHOOTABLE+FRIEND",
    "Thing 2\nInitial frame = 972",
    "Thing 2\nPain sound = 113",
    "Thing 140\nHit points = 5",
    "Frame 174\nSprite number = 139",
    "Frame 174\nNext frame = 968",
    "Frame 968\nDuration = 5",
    "[CODEPTR]\nFrame 174 = Detonate",
    "[CODEPTR]\nFrame 174 = Spawn",
    "[CODEPTR]\nFrame 174 = Turn",
    "[CODEPTR]\nFrame 174 = Face",
    "[CODEPTR]\nFrame 174 = Scratch",
    "[CODEPTR]\nFrame 174 = PlaySound",
    "[CODEPTR]\nFrame 174 = RandomJump",
    "[CODEPTR]\nFrame 174 = Die",
    "[CODEPTR]\nFrame 174 = LineEffect",
    "[CODEPTR]\nFrame 174 = Mushroom",
];

#[test]
fn no_addition_of_mbf_gets_into_an_older_game() {
    use CompatibilityStandard::{Boom, Mbf, Vanilla};
    for text in MBF_ADDITIONS {
        // What stands beside the addition still counts.
        let patch = Patch::read(format!("{text}\n").as_bytes());
        for standard in [Vanilla, Boom] {
            let mut game = GameDefinitions::builtin_for(standard);
            let problems = patch.apply(&mut game);
            let [problem] = &problems[..] else {
                panic!("{text}: {problems:?}")
            };
            assert!(problem.to_string().contains("is newer than"), "{text}");
            let mut expected = GameDefinitions::builtin_for(standard);
            if let Some((_, bits)) = text.split_once("Bits") {
                let mut zombie = *expected.thing(2).unwrap();
                zombie.flags = zombie.flags.with_bits(0x6);
                expected.replace_thing(2, zombie);
                assert!(!bits.is_empty());
            }
            assert_eq!(game, expected, "{text}");
        }
        let mut game = GameDefinitions::builtin_for(Mbf);
        assert!(patch.apply(&mut game).is_empty(), "{text}");
    }
}

#[test]
fn no_property_of_mbf21_gets_into_an_older_game() {
    use CompatibilityStandard::{Boom, Mbf, Mbf21, Vanilla};
    for text in [
        "Thing 2\nInfighting group = 1",
        "Thing 2\nMBF21 Bits = RIP",
        "Thing 2\nMelee range = 6553600",
        "Frame 5\nMBF21 Bits = 1",
        "Frame 5\nArgs1 = 1",
        "Weapon 1\nMBF21 Bits = SILENT",
        "Weapon 1\nAmmo per shot = 3",
        "Thing 145\nHit points = 5",
        "Frame 1076\nDuration = 5",
        "Frame 5\nNext frame = 1076",
        "Frame 5\nSprite number = 145",
        "Thing 2\nPain sound = 500",
    ] {
        let patch = Patch::read(format!("{text}\n").as_bytes());
        for standard in [Vanilla, Boom, Mbf] {
            let mut game = GameDefinitions::builtin_for(standard);
            let problems = patch.apply(&mut game);
            assert_eq!(problems.len(), 1, "{text}");
            assert!(problems[0].to_string().contains("is newer than"));
            assert_eq!(game, GameDefinitions::builtin_for(standard));
        }
        // An argument its state has no use for is a problem of its own.
        let mut game = GameDefinitions::builtin_for(Mbf21);
        let problems = patch.apply(&mut game);
        let mut texts = problems.iter().map(ToString::to_string);
        assert!(texts.all(|it| !it.contains("is newer than")), "{text}");
    }
}

#[test]
fn only_wads_that_name_an_older_level_lose_what_is_newer() {
    let bouncing = |complvl: Option<&str>| {
        let mut lumps: Vec<(&str, &[u8])> =
            vec![("DEHACKED", b"Thing 2\nHit points = 9\nBits = 0x20000006\n")];
        lumps.push(("MAP01", b""));
        lumps.extend(complvl.map(|text| ("COMPLVL", text.as_bytes())));
        let mut store = ResourceStore::new();
        store.mount_wad_bytes("test.wad", wad(&lumps)).unwrap();
        // The definitions go by the WAD that any of its lumps is in.
        let lump = store.mount_ids().next().unwrap();
        let marker = store.mount_entries(lump).unwrap().next().unwrap();
        let zombie = *store.definitions_for(marker).map_thing(3004).unwrap();
        assert_eq!(zombie.health, 9);
        assert!(zombie.flags.solid);
        zombie.flags.bounces
    };
    assert!(bouncing(None));
    assert!(bouncing(Some("mbf")));
    assert!(bouncing(Some("mbf21")));
    assert!(!bouncing(Some("boom")));
    assert!(!bouncing(Some("vanilla")));
}

/// The definitions for a map in a WAD with these lumps.
fn definitions_with(lumps: &[(&str, &[u8])]) -> &'static GameDefinitions {
    let mut store = ResourceStore::new();
    store.mount_wad_bytes("test.wad", wad(lumps)).unwrap();
    let mount = store.mount_ids().next().unwrap();
    let marker = store.mount_entries(mount).unwrap().next().unwrap();
    store.definitions_for(marker)
}

#[test]
fn only_a_wad_that_needs_id24_has_its_things() {
    let has_ghoul = |lumps: &[(&str, &[u8])]| {
        definitions_with(lumps).map_thing(0x9000).is_some()
    };
    assert!(!has_ghoul(&[("MAP01", b"")]));
    assert!(!has_ghoul(&[("DEHACKED", b"Doom version = 2021\n")]));
    let id24: (&str, &[u8]) = ("DEHACKED", b"Doom version = 2024\n");
    assert!(has_ghoul(&[id24]));
    assert!(!has_ghoul(&[id24, ("COMPLVL", b"mbf21")]));
    assert!(!has_ghoul(&[id24, ("COMPLVL", b"vanilla")]));
}

#[test]
fn no_addition_of_id24_gets_into_an_older_game() {
    use CompatibilityStandard::{Id24, Mbf21, Vanilla};
    for text in [
        "Thing -1879048192\nHit points = 5",
        "Frame -1879048150\nDuration = 5",
        "Frame 5\nNext frame = -1879048150",
        "Frame 5\nSprite number = -1879048192",
        "Thing 2\nPain sound = -1879048192",
    ] {
        let patch = Patch::read(text.as_bytes());
        for standard in [Vanilla, Mbf21] {
            let mut game = GameDefinitions::builtin_for(standard);
            let problems = patch.apply(&mut game);
            assert_eq!(problems.len(), 1, "{text}");
            assert!(problems[0].to_string().contains("is newer than"));
            assert_eq!(game, GameDefinitions::builtin_for(standard));
        }
        let mut game = GameDefinitions::builtin_for(Id24);
        assert!(patch.apply(&mut game).is_empty(), "{text}");
        assert_ne!(game, GameDefinitions::builtin_for(Id24), "{text}");
    }
}
