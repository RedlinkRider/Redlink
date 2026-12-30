use redlink_definitions::CompatibilityStandard::{Id24, Mbf21};

use super::Patch;

fn needs_id24(text: &str) -> bool {
    Patch::read(text.as_bytes()).standard() == Some(Id24)
}

#[test]
fn rows_and_properties_of_id24_show_that_a_patch_needs_it() {
    for text in [
        "Thing -1879048192\nHit points = 5",
        "Frame -1879048150\nDuration = 5",
        "Weapon -1879048192\nBobbing frame = 1",
        "Ammo -1879048192\nMax ammo = 5",
        "Thing 2\nInitial frame = -1879048150",
        "Pointer 1 (Frame 174)\nCodep frame = -1879048150",
        "[CODEPTR]\nFrame -1879048150 = Look",
        "[SPRITES]\n-1879048192 = ABCD",
        "Thing 2\nPickup item type = 1",
        "Frame 5\nTranmap = GLASS",
        "Weapon 1\nSlot = 3",
        "Ammo 1\nBox ammo = 3",
        "[STRINGS]\nUSER_PIZZA = Yum",
    ] {
        assert!(needs_id24(text), "{text}");
    }
}

#[test]
fn what_older_patches_can_have_too_shows_nothing() {
    for text in [
        "",
        "Doom version = 21",
        "Thing 2\nDropped item = 64",
        "Thing 2\nBits = 0x90000000",
        "Thing 2\nMBF21 Bits = 0x90000000",
        "Thing 2\nFast speed = -1",
        // It belongs to weapons.
        "Thing 2\nSlot = 3",
        "[STRINGS]\nSlot = 3",
    ] {
        assert!(!needs_id24(text), "{text}");
    }
}

#[test]
fn the_newest_version_a_patch_names_counts() {
    let text = b"Doom version = 2021\nThing 2\nDoom version = 19\n";
    assert_eq!(Patch::read(text).standard(), Some(Mbf21));
}
