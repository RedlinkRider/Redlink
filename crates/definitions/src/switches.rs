//! The wall textures that classic Doom exchanges when a switch is pressed.
//!
//! The switch list is a fact from id Software's released Doom source
//! (`p_switch.c`, GPL-2.0); no code is copied.

use crate::LumpName;

/// Name stems of the classic switch textures. Each stem `X` pairs the
/// released look `SW1X` with the pressed look `SW2X`. Classic Doom limits
/// the list by game version; Redlink accepts every pair whose two
/// textures exist. A pair in which both looks are the same texture is
/// found as its first look.
const SWITCH_STEMS: [&str; 40] = [
    "BRCOM", "BRN1", "BRN2", "BRNGN", "BROWN", "COMM", "COMP", "DIRT", "EXIT",
    "GRAY", "GRAY1", "METAL", "PIPE", "SLAD", "STARG", "STON1", "STON2",
    "STONE", "STRTN", "BLUE", "CMT", "GARG", "GSTON", "HOT", "LION", "SATYR",
    "SKIN", "VINE", "WOOD", "PANEL", "ROCK", "MET2", "WDMET", "BRIK", "MOD1",
    "ZIM", "STON6", "TEK", "MARB", "SKULL",
];

/// The switch texture pairs of classic Doom, in list order.
///
/// Each pair holds the released look and then the pressed one. The list
/// covers every game version, so a caller must check that both textures of a
/// pair exist in the loaded game.
///
/// ```
/// use redlink_definitions::{LumpName, classic_switch_pairs, switch_pair};
///
/// # fn main() -> Result<(), redlink_definitions::LumpNameError> {
/// let pairs = classic_switch_pairs();
/// let released = LumpName::parse("SW1BRCOM")?;
/// let pressed = LumpName::parse("SW2BRCOM")?;
/// assert_eq!(pairs.first(), Some(&[released, pressed]));
///
/// // Either look is exchanged for the other.
/// assert_eq!(switch_pair(released, &pairs), Some((0, pressed)));
/// assert_eq!(switch_pair(pressed, &pairs), Some((1, released)));
/// assert_eq!(switch_pair(LumpName::parse("STARTAN3")?, &pairs), None);
/// # Ok(())
/// # }
/// ```
#[must_use]
pub fn classic_switch_pairs() -> Vec<[LumpName; 2]> {
    SWITCH_STEMS
        .iter()
        .filter_map(|stem| {
            Some([
                LumpName::parse(&format!("SW1{stem}")).ok()?,
                LumpName::parse(&format!("SW2{stem}")).ok()?,
            ])
        })
        .collect()
}

/// Position of a switch texture in the list of `pairs` and the texture
/// that replaces it, or `None` if `name` is not a switch texture.
///
/// Either look of a pair may be the one a map starts with. The position
/// counts single textures, two for each pair, so of several switch textures
/// on one side the lowest position is the one a press changes. See
/// [`classic_switch_pairs`] for an example.
#[must_use]
pub fn switch_pair(
    name: LumpName,
    pairs: &[[LumpName; 2]],
) -> Option<(usize, LumpName)> {
    pairs.iter().enumerate().find_map(|(index, pair)| {
        let look = pair.iter().position(|texture| *texture == name)?;
        Some((index * 2 + look, *pair.get(1 - look)?))
    })
}
