use redlink_definitions::{GameDefinitions, SpriteId, StateId};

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
