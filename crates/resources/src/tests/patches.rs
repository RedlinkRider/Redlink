use redlink_definitions::StateId;

use super::*;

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
