//! Saved games name actor classes, state labels, weapons and lumps by their
//! names, so a definition added later does not change what a save means. A
//! state has only its number, which never changes.

use redlink_definitions::actors::{ActorClass, StateLabel, WeaponType};
use redlink_definitions::{LumpName, StateId};
use serde_json::{from_str, to_string};

#[test]
fn definitions_are_written_by_name() -> Result<(), serde_json::Error> {
    assert_eq!(to_string(&ActorClass::DoomImp)?, "\"DoomImp\"");
    assert_eq!(to_string(&StateLabel::XDeath)?, "\"XDeath\"");
    assert_eq!(to_string(&StateId(442))?, "442");
    assert_eq!(to_string(&WeaponType::Bfg9000)?, "\"Bfg9000\"");
    Ok(())
}

#[test]
fn every_weapon_and_its_class_read_back() -> Result<(), serde_json::Error> {
    for weapon in WeaponType::ALL {
        assert_eq!(from_str::<WeaponType>(&to_string(&weapon)?)?, weapon);
        let class = weapon.class();
        assert_eq!(from_str::<ActorClass>(&to_string(&class)?)?, class);
    }
    Ok(())
}

#[test]
fn unknown_names_are_refused() {
    assert!(from_str::<ActorClass>("\"Cacodaemon\"").is_err());
    assert!(from_str::<StateLabel>("\"Sleep\"").is_err());
}

#[test]
fn lump_names_read_back_and_stay_valid() -> Result<(), serde_json::Error> {
    for name in ["", "FLOOR7_2", "E1M1"] {
        let lump: LumpName = from_str(&format!("\"{name}\""))?;
        assert_eq!(lump.as_str(), name);
        assert_eq!(to_string(&lump)?, format!("\"{name}\""));
    }
    assert!(from_str::<LumpName>("\"NINEBYTES\"").is_err());
    assert!(from_str::<LumpName>("\"É\"").is_err());
    Ok(())
}
