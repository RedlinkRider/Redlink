//! The story text after an episode, or between Doom II's map groups, and
//! the flat it is typed over. Source: `F_StartFinale`.

use crate::GameMission;

/// The source names of a finale's strings, to look up with
/// [`GameDefinitions::string`](crate::GameDefinitions::string). See the
/// [example](finale_text).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FinaleText {
    /// The string that names the flat behind the text.
    pub flat: String,
    /// The text.
    pub text: String,
}

/// The finale text shown on leaving `map` in `mission`'s game. TNT and
/// Plutonia have their own texts over Doom II's flats.
#[must_use]
///
/// ```
/// use redlink_definitions::{GameDefinitions, GameMission, finale_text};
///
/// let mission = GameMission::DoomII;
/// assert!(finale_text("MAP01", mission).is_none());
/// let finale = finale_text("MAP06", mission).ok_or("missing finale")?;
/// let flat = GameDefinitions::builtin().string(mission, &finale.flat);
/// assert_eq!(flat, Some("SLIME16"));
/// # Ok::<(), &'static str>(())
/// ```
pub fn finale_text(map: &str, mission: GameMission) -> Option<FinaleText> {
    let map = map.to_ascii_uppercase();
    let (flat, text) = if let Some(number) = map.strip_prefix("MAP") {
        let number = number.parse::<u8>().ok()?;
        let part = match number {
            6 => 1,
            11 => 2,
            20 => 3,
            30 => 4,
            15 => 5,
            31 => 6,
            _ => return None,
        };
        let game = match mission {
            GameMission::Tnt => 'T',
            GameMission::Plutonia => 'P',
            GameMission::Doom | GameMission::DoomII => 'C',
        };
        (format!("BGFLAT{number:02}"), format!("{game}{part}TEXT"))
    } else {
        let episode = map.strip_prefix('E')?.chars().next()?;
        if !('1'..='4').contains(&episode) {
            return None;
        }
        (format!("BGFLATE{episode}"), format!("E{episode}TEXT"))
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
            assert_eq!(mission.string(&finale.flat), Some(flat));
            assert_eq!(finale.text, text);
            assert!(mission.string(text).is_some(), "{text}");
        }
        assert_eq!(finale_text("MAP07", GameMission::DoomII), None);
    }
}
