//! Endings as a WAD defines them, instead of the original's.

use crate::{LumpName, SoundId};

/// An ending of a WAD's own. Source: the `finale` lumps of ID24.
///
/// ```
/// use redlink_definitions::{FinaleDefinition, FinaleKind, LumpName};
///
/// let ending = FinaleDefinition {
///     background: LumpName::parse("CREDIT")?,
///     music: LumpName::parse("D_VICTOR")?,
///     music_loops: true,
///     goes_on: false,
///     kind: FinaleKind::Picture,
/// };
/// assert_eq!(ending.background.as_str(), "CREDIT");
/// # Ok::<(), redlink_definitions::LumpNameError>(())
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FinaleDefinition {
    /// The picture that shows.
    pub background: LumpName,
    /// The song.
    pub music: LumpName,
    /// Whether the song starts over once it is through.
    pub music_loops: bool,
    /// Whether the next map follows, instead of the end of the game. Source:
    /// `donextmap`.
    pub goes_on: bool,
    /// What shows.
    pub kind: FinaleKind,
}

/// The kinds of ending. See the [example](FinaleDefinition).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FinaleKind {
    /// The background and nothing else.
    Picture,
    /// Two pictures side by side that scroll by.
    BunnyScroll(BunnyScrollDefinition),
}

/// What scrolls by and shows at its end. See the
/// [example](FinaleDefinition).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BunnyScrollDefinition {
    /// The picture to the left of the background, which scrolls in. Source:
    /// `stitchimage`.
    pub other_picture: LumpName,
    /// The pictures that take turns at the end, such as `END0` to `END6`.
    pub closing_pictures: Vec<LumpName>,
    /// What plays with each of them but the first.
    pub sound: Option<SoundId>,
    /// Where they stand on the page of 320 by 200, across and down.
    pub position: [i32; 2],
}
