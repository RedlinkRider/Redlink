//! The music lump of each level and `IDMUS` code.

use crate::{LumpName, MapNamingScheme};

// Lump names and cheat numbering are cross-checked against DoomWiki's music
// and cheat references: https://doomwiki.org/wiki/Music and
// https://doomwiki.org/wiki/Cheat_codes.

const DOOM_EPISODE_MUSIC: [&str; 27] = [
    "D_E1M1", "D_E1M2", "D_E1M3", "D_E1M4", "D_E1M5", "D_E1M6", "D_E1M7",
    "D_E1M8", "D_E1M9", "D_E2M1", "D_E2M2", "D_E2M3", "D_E2M4", "D_E2M5",
    "D_E2M6", "D_E2M7", "D_E2M8", "D_E2M9", "D_E3M1", "D_E3M2", "D_E3M3",
    "D_E3M4", "D_E3M5", "D_E3M6", "D_E3M7", "D_E3M8", "D_E3M9",
];

// Original Doom maps episode 4 to earlier songs; its WAD has no E4 music.
// Source: linuxdoom-1.10/s_sound.c, `spmus` (id Software DOOM source).
const EPISODE_FOUR_FALLBACKS: [&str; 9] = [
    "D_E3M4", "D_E3M2", "D_E3M3", "D_E1M5", "D_E2M7", "D_E2M4", "D_E2M6",
    "D_E2M5", "D_E1M9",
];

// Track slots follow the commercial branch in linuxdoom-1.10/s_sound.c.
const DOOM_II_MUSIC: [&str; 32] = [
    "D_RUNNIN", "D_STALKS", "D_COUNTD", "D_BETWEE", "D_DOOM", "D_THE_DA",
    "D_SHAWN", "D_DDTBLU", "D_IN_CIT", "D_DEAD", "D_STLKS2", "D_THEDA2",
    "D_DOOM2", "D_DDTBL2", "D_RUNNI2", "D_DEAD2", "D_STLKS3", "D_ROMERO",
    "D_SHAWN2", "D_MESSAG", "D_COUNT2", "D_DDTBL3", "D_AMPIE", "D_THEDA3",
    "D_ADRIAN", "D_MESSG2", "D_ROMER2", "D_TENSE", "D_SHAWN3", "D_OPENIN",
    "D_EVIL", "D_ULTIMA",
];

/// Returns the classic Doom track assigned to a level marker.
///
/// The returned name is metadata only; callers resolve it through the mounted
/// resource store so PWAD overrides retain normal precedence. Episode 4 uses
/// the original Doom fallback songs when no map-specific `D_E4M#` is present.
///
/// ```
/// # fn main() -> Result<(), redlink_definitions::LumpNameError> {
/// use redlink_definitions::{
///     LumpName, MapNamingScheme, classic_cheat_music, classic_level_music,
/// };
///
/// let map = LumpName::parse("E1M1")?;
/// assert_eq!(classic_level_music(map), Some("D_E1M1"));
///
/// // `idmus11` in Doom, `idmus01` in Doom II.
/// let episodes = classic_cheat_music(MapNamingScheme::Episodes, 1, 1);
/// assert_eq!(episodes, Some("D_E1M1"));
/// let numbered = classic_cheat_music(MapNamingScheme::Numbered, 0, 1);
/// assert_eq!(numbered, Some("D_RUNNIN"));
/// # Ok(())
/// # }
/// ```
#[must_use]
pub fn classic_level_music(map: LumpName) -> Option<&'static str> {
    let name = map.as_str();
    if let Some((episode, level)) = crate::parse_episode_map(name) {
        if episode == 4 {
            return EPISODE_FOUR_FALLBACKS.get(usize::from(level - 1)).copied();
        }
        let index = usize::from(episode - 1) * 9 + usize::from(level - 1);
        return DOOM_EPISODE_MUSIC.get(index).copied();
    }
    let digits = name.strip_prefix("MAP")?;
    if digits.len() != 2 || !digits.bytes().all(|digit| digit.is_ascii_digit())
    {
        return None;
    }
    let number = digits.parse::<usize>().ok()?;
    DOOM_II_MUSIC.get(number.checked_sub(1)?).copied()
}

/// Returns the classic `idmus` song for two decimal cheat digits.
///
/// For numbered games, `first` and `second` are tens and units digits from
/// `01` through `35`. For episodic games, each digit is an episode (1–3)
/// and map (1–9); digits 41–45 select special tracks.
/// Invalid or zero selections return `None`.
/// See [`classic_level_music`] for the shared naming example.
#[must_use]
pub fn classic_cheat_music(
    scheme: MapNamingScheme,
    first: u8,
    second: u8,
) -> Option<&'static str> {
    match scheme {
        MapNamingScheme::Numbered if first <= 3 && second <= 9 => {
            let number = first * 10 + second;
            match number {
                1..=32 => DOOM_II_MUSIC.get(usize::from(number - 1)).copied(),
                33 => Some("D_READ_M"),
                34 => Some("D_DM2TTL"),
                35 => Some("D_DM2INT"),
                _ => None,
            }
        }
        MapNamingScheme::Episodes if (1..=3).contains(&first) => {
            if !(1..=9).contains(&second) {
                return None;
            }
            let index = usize::from(first - 1) * 9 + usize::from(second - 1);
            DOOM_EPISODE_MUSIC.get(index).copied()
        }
        MapNamingScheme::Episodes if first == 4 => match second {
            1 => Some("D_INTER"),
            2 => Some("D_INTRO"),
            3 => Some("D_BUNNY"),
            4 => Some("D_VICTOR"),
            // QUIRK: 45 reaches mus_introa, the song after mus_victor, as in
            // ST_Responder.
            5 => Some("D_INTROA"),
            _ => None,
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests;
