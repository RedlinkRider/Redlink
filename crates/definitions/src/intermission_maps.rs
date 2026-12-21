//! The episode maps behind Doom's intermission: where each level sits and
//! the animations drawn over the map. Source: `lnodes`, `epsd0animinfo`,
//! `epsd1animinfo`, `epsd2animinfo` and `WI_updateAnimatedBack`.

/// When an animation runs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IntermissionAnimationKind {
    /// Cycles its frames all the time.
    Always,
    /// Shows only while entering this level, numbered from 0, and stops on
    /// its last frame.
    Entering(u8),
}

/// One animation; [`episode_animation_lump`] names its frames.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IntermissionAnimation {
    /// Condition controlling when the animation runs: always or while entering a numbered level.
    pub kind: IntermissionAnimationKind,
    /// Tics between animation frame advances.
    pub period_tics: u8,
    /// Number of frames in the animation.
    pub frames: u8,
    /// Animation origin as `[x, y]` in the intermission map's 320-by-200 coordinate space.
    pub position: [i16; 2],
}

/// The picture of one frame of an animation: `episode` counts from 1,
/// `animation` is its place in [`EpisodeMap::animations`].
/// See the [example](episode_map).
#[must_use]
pub fn episode_animation_lump(
    episode: u8,
    animation: usize,
    frame: u8,
) -> String {
    format!("WIA{}{animation:02}{frame:02}", episode.saturating_sub(1))
}

/// An episode's map: the spot of each of its nine levels, and its
/// animations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EpisodeMap {
    /// Nine level-marker positions, indexed by zero-based map number within the episode.
    pub level_spots: [[i16; 2]; 9],
    /// Animations drawn over this episode's intermission map.
    pub animations: &'static [IntermissionAnimation],
}

const fn always(period_tics: u8, position: [i16; 2]) -> IntermissionAnimation {
    IntermissionAnimation {
        kind: IntermissionAnimationKind::Always,
        period_tics,
        frames: 3,
        position,
    }
}

const fn entering(
    level: u8,
    frames: u8,
    position: [i16; 2],
) -> IntermissionAnimation {
    IntermissionAnimation {
        kind: IntermissionAnimationKind::Entering(level),
        period_tics: 11,
        frames,
        position,
    }
}

const EPISODE_MAPS: [EpisodeMap; 3] = [
    EpisodeMap {
        level_spots: [
            [185, 164],
            [148, 143],
            [69, 122],
            [209, 102],
            [116, 89],
            [166, 55],
            [71, 56],
            [135, 29],
            [71, 24],
        ],
        animations: &[
            always(11, [224, 104]),
            always(11, [184, 160]),
            always(11, [112, 136]),
            always(11, [72, 112]),
            always(11, [88, 96]),
            always(11, [64, 48]),
            always(11, [192, 40]),
            always(11, [136, 16]),
            always(11, [80, 16]),
            always(11, [64, 24]),
        ],
    },
    EpisodeMap {
        level_spots: [
            [254, 25],
            [97, 50],
            [188, 64],
            [128, 78],
            [214, 92],
            [133, 130],
            [208, 136],
            [148, 140],
            [235, 158],
        ],
        animations: &[
            entering(1, 1, [128, 136]),
            entering(2, 1, [128, 136]),
            entering(3, 1, [128, 136]),
            entering(4, 1, [128, 136]),
            entering(5, 1, [128, 136]),
            entering(6, 1, [128, 136]),
            entering(7, 1, [128, 136]),
            entering(8, 3, [192, 144]),
            entering(8, 1, [128, 136]),
        ],
    },
    EpisodeMap {
        level_spots: [
            [156, 168],
            [48, 154],
            [174, 95],
            [265, 75],
            [130, 48],
            [279, 23],
            [198, 48],
            [140, 25],
            [281, 136],
        ],
        animations: &[
            always(11, [104, 168]),
            always(11, [40, 136]),
            always(11, [160, 96]),
            always(11, [104, 80]),
            always(11, [120, 32]),
            always(8, [40, 0]),
        ],
    },
];

/// The map of an episode counted from 1; the fourth episode has none.
///
/// ```
/// use redlink_definitions::{episode_map, episode_animation_lump, par_seconds};
///
/// if let Some(map) = episode_map(1) {
///     for (index, animation) in map.animations.iter().enumerate() {
///         for frame in 0..animation.frames {
///             println!("{}", episode_animation_lump(1, index, frame));
///         }
///     }
/// }
/// assert!(par_seconds("E1M1").is_some());
/// ```
#[must_use]
pub fn episode_map(episode: u8) -> Option<&'static EpisodeMap> {
    EPISODE_MAPS.get(usize::from(episode.checked_sub(1)?))
}
