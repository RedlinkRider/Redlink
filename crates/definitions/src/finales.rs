//! The story text after an episode, or between Doom II's map groups, and
//! the flat it is typed over. Source: `F_StartFinale`.

use crate::GameMission;

/// The flat behind a finale text and the text's source name.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FinaleText {
    /// Flat lump name displayed behind this finale text.
    pub flat: &'static str,
    /// Finale text selected for this map and game mission.
    pub text: String,
}

/// The finale text shown on leaving `map` in `mission`'s game. TNT and
/// Plutonia have their own texts over Doom II's flats.
#[must_use]
///
/// ```
/// use redlink_definitions::{finale_text, GameMission, MapNamingScheme, COMMERCIAL_TITLE_PAGES};
///
/// let mission = GameMission::for_scheme(MapNamingScheme::Numbered);
/// assert!(mission.string("HUSTR_1").is_some());
/// assert!(COMMERCIAL_TITLE_PAGES.iter().all(|page| page.tics > 0));
/// assert!(finale_text("MAP01", mission).is_none());
/// let finale = finale_text("MAP06", mission).ok_or("missing finale")?;
/// assert!(!finale.text.is_empty());
/// # Ok::<(), &'static str>(())
/// ```
pub fn finale_text(map: &str, mission: GameMission) -> Option<FinaleText> {
    let map = map.to_ascii_uppercase();
    let (flat, text) = if let Some(number) = map.strip_prefix("MAP") {
        let (flat, part) = match number.parse::<u8>().ok()? {
            6 => ("SLIME16", 1),
            11 => ("RROCK14", 2),
            20 => ("RROCK07", 3),
            30 => ("RROCK17", 4),
            15 => ("RROCK13", 5),
            31 => ("RROCK19", 6),
            _ => return None,
        };
        let game = match mission {
            GameMission::Tnt => 'T',
            GameMission::Plutonia => 'P',
            GameMission::Doom | GameMission::DoomII => 'C',
        };
        (flat, format!("{game}{part}TEXT"))
    } else {
        let episode = map.strip_prefix('E')?.chars().next()?;
        let flat = match episode {
            '1' => "FLOOR4_8",
            '2' => "SFLR6_1",
            '3' => "MFLR8_4",
            '4' => "MFLR8_3",
            _ => return None,
        };
        (flat, format!("E{episode}TEXT"))
    };
    Some(FinaleText { flat, text })
}

#[cfg(test)]
mod tests {
    use super::finale_text;
    use crate::GameMission;

    #[test]
    fn each_finale_has_its_flat_and_an_original_text() {
        for (map, mission, flat, text) in [
            ("E1M8", GameMission::Doom, "FLOOR4_8", "E1TEXT"),
            ("E4M8", GameMission::Doom, "MFLR8_3", "E4TEXT"),
            ("MAP06", GameMission::DoomII, "SLIME16", "C1TEXT"),
            ("MAP15", GameMission::Tnt, "RROCK13", "T5TEXT"),
            ("MAP31", GameMission::Plutonia, "RROCK19", "P6TEXT"),
        ] {
            let finale = finale_text(map, mission).unwrap();
            assert_eq!((finale.flat, finale.text.as_str()), (flat, text));
            assert!(mission.string(text).is_some(), "{text}");
        }
        assert_eq!(finale_text("MAP07", GameMission::DoomII), None);
    }
}
