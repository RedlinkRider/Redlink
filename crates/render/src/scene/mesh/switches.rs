//! Classic switch textures.
//!
//! The switch list is a fact from id Software's released Doom source
//! (`p_switch.c`, GPL-2.0); no code is copied.

use redlink_resources::LumpName;

use super::SceneBatch;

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

/// Which texture of a side a wall quad shows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum WallPart {
    Top,
    Middle,
    Bottom,
}

/// A surface whose texture a switch press exchanges.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SceneSwitch {
    /// Linedef index in decoded map order.
    pub line: usize,
    /// Index into [`super::MapScene::batches`]; the batch holds only this
    /// surface.
    pub batch: usize,
    /// Material shown while the switch is in its other state.
    pub toggled_material: usize,
}

/// The switch texture pairs of classic Doom, in list order.
pub(super) fn classic_pairs() -> Vec<[LumpName; 2]> {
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
/// that replaces it. Either look of a pair may be the one a map starts
/// with.
fn switch_pair(
    name: LumpName,
    pairs: &[[LumpName; 2]],
) -> Option<(usize, LumpName)> {
    pairs.iter().enumerate().find_map(|(index, pair)| {
        let look = pair.iter().position(|texture| *texture == name)?;
        Some((index * 2 + look, *pair.get(1 - look)?))
    })
}

/// The part of a side that a press changes, and its replacement texture.
///
/// Classic Doom walks its switch list and, for each entry, tests the top,
/// middle and bottom texture in that order; the first hit changes and the
/// others stay.
pub(super) fn switch_part(
    top: Option<LumpName>,
    middle: Option<LumpName>,
    bottom: Option<LumpName>,
    pairs: &[[LumpName; 2]],
) -> Option<(WallPart, LumpName)> {
    [
        (WallPart::Top, top),
        (WallPart::Middle, middle),
        (WallPart::Bottom, bottom),
    ]
    .into_iter()
    .filter_map(|(part, name)| {
        let (position, other) = switch_pair(name?, pairs)?;
        Some((position, part, other))
    })
    // `min_by_key` keeps the first of equal keys: top, middle, bottom.
    .min_by_key(|(position, ..)| *position)
    .map(|(_, part, other)| (part, other))
}

/// Splits batches so every index range in `ranges` is a batch of its own,
/// and returns each range's batch index, or `None` for a range that no
/// batch contains.
pub(super) fn isolate_batches(
    batches: &mut Vec<SceneBatch>,
    ranges: &[(u32, u32)],
) -> Vec<Option<usize>> {
    for &(first, count) in ranges {
        let Some(end) = first.checked_add(count) else { continue };
        let Some(index) = batches.iter().position(|batch| {
            batch.first_index <= first
                && batch
                    .first_index
                    .checked_add(batch.index_count)
                    .is_some_and(|batch_end| end <= batch_end)
        }) else {
            continue;
        };
        let Some(batch) = batches.get(index).copied() else { continue };
        let piece = |first_index: u32, index_count: u32| SceneBatch {
            material: batch.material,
            first_index,
            index_count,
        };
        let batch_end = batch.first_index + batch.index_count;
        let pieces = [
            piece(batch.first_index, first - batch.first_index),
            piece(first, count),
            piece(end, batch_end - end),
        ];
        batches.splice(
            index..=index,
            pieces.into_iter().filter(|piece| piece.index_count > 0),
        );
    }
    ranges
        .iter()
        .map(|&(first, count)| {
            batches.iter().position(|batch| {
                batch.first_index == first && batch.index_count == count
            })
        })
        .collect()
}
