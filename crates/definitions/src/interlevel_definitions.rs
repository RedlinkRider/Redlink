//! Screens between maps as a WAD defines them, instead of the original's.

use crate::LumpName;

/// What is behind the tallies, or behind the page that names the next map.
/// Source: the `interlevel` lumps of ID24.
///
/// ```
/// use redlink_definitions::{
///     InterlevelAnimation, InterlevelCondition, InterlevelDefinition,
///     InterlevelDuration, InterlevelFrame, InterlevelLayer, LumpName,
/// };
///
/// let torch = InterlevelAnimation {
///     position: [100, 80],
///     frames: vec![InterlevelFrame {
///         picture: LumpName::parse("TORCH1")?,
///         duration: InterlevelDuration::Endless,
///         random_start: false,
///     }],
///     conditions: vec![InterlevelCondition::Visited(3)],
/// };
/// let page = InterlevelDefinition {
///     background: LumpName::parse("CASTLE")?,
///     music: LumpName::parse("D_INTER")?,
///     layers: vec![InterlevelLayer {
///         animations: vec![torch],
///         conditions: Vec::new(),
///     }],
/// };
/// assert_eq!(page.pictures().count(), 2);
/// # Ok::<(), redlink_definitions::LumpNameError>(())
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InterlevelDefinition {
    /// The picture behind everything else.
    pub background: LumpName,
    /// The song.
    pub music: LumpName,
    /// What lies over the background, from back to front.
    pub layers: Vec<InterlevelLayer>,
}

impl InterlevelDefinition {
    /// Every picture that can show, the background first. See the
    /// [example](Self).
    pub fn pictures(&self) -> impl Iterator<Item = LumpName> + '_ {
        let animations = self.layers.iter().flat_map(|it| &it.animations);
        let frames = animations.flat_map(|it| &it.frames);
        std::iter::once(self.background).chain(frames.map(|it| it.picture))
    }
}

/// Animations that show together. See the [example](InterlevelDefinition).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InterlevelLayer {
    /// The animations, from back to front.
    pub animations: Vec<InterlevelAnimation>,
    /// What all has to be so for the layer to show.
    pub conditions: Vec<InterlevelCondition>,
}

/// Pictures that take turns at one place. See the
/// [example](InterlevelDefinition).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InterlevelAnimation {
    /// Where it is on the page of 320 by 200, across and down.
    pub position: [i32; 2],
    /// The pictures in their order, which starts over after the last one; at
    /// least one.
    pub frames: Vec<InterlevelFrame>,
    /// What all has to be so for the animation to show.
    pub conditions: Vec<InterlevelCondition>,
}

/// One picture of an animation. See the [example](InterlevelDefinition).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InterlevelFrame {
    /// Its lump.
    pub picture: LumpName,
    /// How long it shows.
    pub duration: InterlevelDuration,
    /// Whether it shows for a random part of that if the page starts with it.
    pub random_start: bool,
}

/// How long a picture shows, in tics; at least 1. See the
/// [example](InterlevelDefinition).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InterlevelDuration {
    /// As long as the page.
    Endless,
    /// Always the same.
    Fixed(u32),
    /// Anew each time, both ends included.
    Random {
        /// The shortest time.
        least: u32,
        /// The longest time.
        most: u32,
    },
}

/// Something that has to be so when a page starts. The page is about the map
/// left if it shows the tallies, and else about the map entered. Maps count
/// by their number, which is that within the episode for a name such as
/// `E2M3`. See the [example](InterlevelDefinition).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InterlevelCondition {
    /// The page's map has a higher number.
    MapAbove(i32),
    /// The page's map has this number.
    MapIs(i32),
    /// The player has finished the map with this number.
    Visited(i32),
    /// The page's map is not a secret one.
    NotSecret,
    /// The player has been to a secret map.
    SecretVisited,
    /// The page shows the tallies.
    Tallies,
    /// The page names the next map.
    Entering,
}
