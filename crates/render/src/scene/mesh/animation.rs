//! Classic wall-texture and flat animation.
//!
//! The animated ranges and their frame time are facts from id Software's
//! released Doom source (`p_spec.c`, GPL-2.0); no code is copied.

use redlink_resources::LumpName;

use super::buffers::material_index;
use super::{Pictures, SceneMaterial, SceneMaterialKind};

/// Every classic animation shows a frame for 8 tics.
const CLASSIC_FRAME_SECONDS: f64 = 8.0 / 35.0;

/// A range of textures or flats that animates: every one defined between
/// `first` and `last`, each shown for `seconds_per_frame`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnimatedRange {
    /// Whether the members are wall textures or flats.
    pub kind: SceneMaterialKind,
    /// First material name in the inclusive animated range.
    pub first: LumpName,
    /// Last material name in the inclusive animated range.
    pub last: LumpName,
    /// Seconds each range member remains visible before advancing.
    pub seconds_per_frame: f64,
}

/// The animated ranges of classic Doom.
pub(super) fn classic_ranges() -> Vec<AnimatedRange> {
    WALL_RANGES
        .iter()
        .map(|range| (SceneMaterialKind::Wall, range))
        .chain(FLAT_RANGES.iter().map(|range| (SceneMaterialKind::Flat, range)))
        .filter_map(|(kind, (first, last))| {
            Some(AnimatedRange {
                kind,
                first: LumpName::parse(first).ok()?,
                last: LumpName::parse(last).ok()?,
                seconds_per_frame: CLASSIC_FRAME_SECONDS,
            })
        })
        .collect()
}

/// Classic animated flats, each named by its first and last member.
const FLAT_RANGES: [(&str, &str); 9] = [
    ("NUKAGE1", "NUKAGE3"),
    ("FWATER1", "FWATER4"),
    ("SWATER1", "SWATER4"),
    ("LAVA1", "LAVA4"),
    ("BLOOD1", "BLOOD3"),
    ("RROCK05", "RROCK08"),
    ("SLIME01", "SLIME04"),
    ("SLIME05", "SLIME08"),
    ("SLIME09", "SLIME12"),
];

/// Classic animated wall textures, each named by its first and last member.
const WALL_RANGES: [(&str, &str); 13] = [
    ("BLODGR1", "BLODGR4"),
    ("SLADRIP1", "SLADRIP3"),
    ("BLODRIP1", "BLODRIP4"),
    ("FIREWALA", "FIREWALL"),
    ("GSTFONT1", "GSTFONT3"),
    ("FIRELAV3", "FIRELAVA"),
    ("FIREMAG1", "FIREMAG3"),
    ("FIREBLU1", "FIREBLU2"),
    ("ROCKRED1", "ROCKRED3"),
    ("BFALL1", "BFALL4"),
    ("SFALL1", "SFALL4"),
    ("WFALL1", "WFALL4"),
    ("DBRAIN1", "DBRAIN4"),
];

/// One animated range used by a scene.
///
/// A range is every texture or flat defined between its first and last
/// member, whatever their names. Each member shows the members in turn,
/// starting from its own position, so neighbours in the range are always
/// one frame apart.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneAnimation {
    /// Material indices of the range's members, in definition order.
    pub frames: Vec<usize>,
    /// Classic number of the first member, which frame selection counts
    /// from: a texture's position in definition order, or a flat's classic
    /// flat number.
    pub first_position: usize,
    /// How long each frame is shown.
    pub seconds_per_frame: f64,
}

impl SceneAnimation {
    /// Material the member at `member` of [`Self::frames`] shows during
    /// animation step `step`.
    fn displayed(&self, member: usize, step: usize) -> Option<usize> {
        let count = self.frames.len();
        let frame =
            (step % count + self.first_position % count + member % count)
                % count;
        self.frames.get(frame).copied()
    }

    /// Redirects this range's members in a material-to-material table to
    /// the frames shown `level_seconds` into the level.
    pub(super) fn apply(&self, level_seconds: f64, shown: &mut [usize]) {
        let step = animation_step(level_seconds, self.seconds_per_frame);
        for (member, material) in self.frames.iter().enumerate() {
            if let (Some(slot), Some(frame)) =
                (shown.get_mut(*material), self.displayed(member, step))
            {
                *slot = frame;
            }
        }
    }
}

/// Animation step shown `level_seconds` into a level when a frame lasts
/// `seconds_per_frame`.
fn animation_step(level_seconds: f64, seconds_per_frame: f64) -> usize {
    // The margin keeps a time that is a whole number of frames, as fixed
    // steps produce, from rounding down into the previous frame.
    let step = (level_seconds.max(0.0) / seconds_per_frame + 1e-6).floor();
    if step.is_finite() { step as usize } else { 0 }
}

/// Finds the animated `ranges` that `materials` uses and appends their
/// missing members, so every frame is available to the renderer.
pub(super) fn add_animations(
    materials: &mut Vec<SceneMaterial>,
    pictures: Pictures<'_>,
    ranges: &[AnimatedRange],
) -> Vec<SceneAnimation> {
    let mut animations = Vec::new();
    for &AnimatedRange { kind, first, last, seconds_per_frame } in ranges {
        // A frame time that is not positive cannot be stepped.
        if seconds_per_frame.is_nan() || seconds_per_frame <= 0.0 {
            continue;
        }
        let sequence = match kind {
            SceneMaterialKind::Wall
            | SceneMaterialKind::MaskedWall
            | SceneMaterialKind::TranslucentWall { .. } => {
                pictures.textures.sequence(first, last)
            }
            SceneMaterialKind::Flat => pictures.flats.sequence(first, last),
            SceneMaterialKind::Sky
            | SceneMaterialKind::TransferredSky { .. } => None,
        };
        // The original refuses ranges of fewer than two members.
        let Some((first_position, names)) =
            sequence.filter(|(_, names)| names.len() >= 2)
        else {
            continue;
        };
        // A range animates every use of its members: on surfaces of the other
        // kind, only those without a namesake there.
        let kinds: &[SceneMaterialKind] = if kind == SceneMaterialKind::Wall {
            &[
                SceneMaterialKind::Wall,
                SceneMaterialKind::MaskedWall,
                SceneMaterialKind::Sky,
                SceneMaterialKind::TransferredSky { mirrored: false },
                SceneMaterialKind::TransferredSky { mirrored: true },
                SceneMaterialKind::Flat,
            ]
        } else {
            &[
                SceneMaterialKind::Flat,
                SceneMaterialKind::Wall,
                SceneMaterialKind::MaskedWall,
            ]
        };
        let mut translucent = Vec::new();
        for material in &*materials {
            if matches!(
                material.kind,
                SceneMaterialKind::TranslucentWall { .. }
            ) && !translucent.contains(&material.kind)
            {
                translucent.push(material.kind);
            }
        }
        let of_flats = kind == SceneMaterialKind::Flat;
        for kind in kinds.iter().copied().chain(translucent) {
            let on_plane = kind == SceneMaterialKind::Flat;
            let used = names.iter().any(|name| {
                let hidden = on_plane != of_flats
                    && if on_plane {
                        pictures.flats.get(*name).is_some()
                    } else {
                        pictures.textures.height(*name).is_some()
                    };
                !hidden
                    && materials.contains(&SceneMaterial { name: *name, kind })
            });
            if !used {
                continue;
            }
            let frames = names
                .iter()
                .map(|name| {
                    material_index(
                        materials,
                        SceneMaterial { name: *name, kind },
                    )
                })
                .collect();
            animations.push(SceneAnimation {
                frames,
                first_position,
                seconds_per_frame,
            });
        }
    }
    animations
}
