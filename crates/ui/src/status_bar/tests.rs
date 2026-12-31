use redlink_resources::LumpName;

use super::{StatusBarAmmo, StatusBarValues, StatusBarWeapon};
use crate::{ScreenPicture, ScreenPictures};

mod values;

/// Pictures by name, size and offset. Each one's image is its place here.
const PICTURES: [(&str, [u16; 2], [i16; 2]); 13] = [
    ("STBAR", [320, 32], [0, 0]),
    ("STNUM0", [14, 16], [0, 0]),
    ("STNUM1", [11, 16], [-1, 0]),
    ("STNUM7", [15, 16], [0, 0]),
    ("STNUM9", [14, 16], [0, 0]),
    ("STMINUS", [8, 6], [0, -5]),
    ("STPRCNT", [13, 16], [0, 0]),
    ("STKEYS3", [7, 7], [0, 0]),
    ("BOX", [10, 20], [2, 5]),
    ("STFST21", [24, 29], [-5, -2]),
    ("STFB0", [35, 31], [0, 1]),
    ("STFDEAD0", [24, 29], [-5, -2]),
    ("TINY", [3, 3], [0, 0]),
];

fn name(name: &str) -> LumpName {
    LumpName::parse(name).unwrap()
}

/// The place of a picture among [`PICTURES`].
fn image(name: &str) -> u32 {
    PICTURES.iter().position(|(it, ..)| *it == name).unwrap() as u32
}

fn pictures() -> ScreenPictures {
    let picture = |&(lump, size, offset): &(&str, [u16; 2], _)| {
        let [width, height] = size;
        let image = image(lump);
        (name(lump), ScreenPicture { image, width, height, offset })
    };
    ScreenPictures::new(PICTURES.iter().map(picture).collect(), None)
}

fn values() -> StatusBarValues {
    StatusBarValues {
        health: 100,
        armor: 77,
        full_armor: 100,
        weapons: vec![
            StatusBarWeapon { number: 0, owned: true, slot: 1, ammo: None },
            StatusBarWeapon { number: 1, owned: true, slot: 2, ammo: Some(0) },
            StatusBarWeapon { number: 2, owned: false, slot: 3, ammo: Some(1) },
        ],
        ready_weapon: 1,
        ammo: vec![
            StatusBarAmmo { number: 0, held: 50, most: 200 },
            StatusBarAmmo { number: 1, held: 0, most: 50 },
        ],
        level: 7,
        ..StatusBarValues::default()
    }
}
