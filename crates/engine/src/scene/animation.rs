//! Classic wall-texture and flat animation.
//!
//! The animated ranges and their frame time are facts from id Software's
//! released Doom source (`p_spec.c`, GPL-2.0); no code is copied.

use redlink_resources::{FlatCatalog, LumpName, WallTextureCatalog};

use super::{SceneMaterial, SceneMaterialKind};

/// Every classic animation shows a frame for 8 tics.
const FRAME_SECONDS: f64 = 8.0 / 35.0;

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
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SceneAnimation {
    /// Material indices of the range's members, in definition order.
    pub frames: Vec<usize>,
    /// Classic number of the first member, which frame selection counts
    /// from: a texture's position in definition order, or a flat's classic
    /// flat number.
    pub first_position: usize,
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

    /// Redirects this range's members in a material-to-material table.
    pub(super) fn apply(&self, step: usize, shown: &mut [usize]) {
        for (member, material) in self.frames.iter().enumerate() {
            if let (Some(slot), Some(frame)) =
                (shown.get_mut(*material), self.displayed(member, step))
            {
                *slot = frame;
            }
        }
    }
}

/// Animation step shown `level_seconds` into a level.
pub(super) fn animation_step(level_seconds: f64) -> usize {
    // The margin keeps a time that is a whole number of frames, as fixed
    // steps produce, from rounding down into the previous frame.
    let step = (level_seconds.max(0.0) / FRAME_SECONDS + 1e-6).floor();
    if step.is_finite() { step as usize } else { 0 }
}

/// Finds the classic animated ranges that `materials` uses and appends
/// their missing members, so every frame is available to the renderer.
pub(super) fn add_animations(
    materials: &mut Vec<SceneMaterial>,
    textures: &WallTextureCatalog,
    flats: &FlatCatalog,
) -> Vec<SceneAnimation> {
    let mut animations = Vec::new();
    let ranges =
        WALL_RANGES.iter().map(|range| (SceneMaterialKind::Wall, range)).chain(
            FLAT_RANGES.iter().map(|range| (SceneMaterialKind::Flat, range)),
        );
    for (kind, (first, last)) in ranges {
        let (Ok(first), Ok(last)) =
            (LumpName::parse(first), LumpName::parse(last))
        else {
            continue;
        };
        let sequence = match kind {
            SceneMaterialKind::Wall => textures.sequence(first, last),
            SceneMaterialKind::Flat => flats.sequence(first, last),
        };
        // The original refuses ranges of fewer than two members.
        let Some((first_position, names)) =
            sequence.filter(|(_, names)| names.len() >= 2)
        else {
            continue;
        };
        let used = names.iter().any(|name| {
            materials.contains(&SceneMaterial { name: *name, kind })
        });
        if !used {
            continue;
        }
        let frames = names
            .iter()
            .map(|name| {
                let key = SceneMaterial { name: *name, kind };
                materials
                    .iter()
                    .position(|material| *material == key)
                    .unwrap_or_else(|| {
                        materials.push(key);
                        materials.len() - 1
                    })
            })
            .collect();
        animations.push(SceneAnimation { frames, first_position });
    }
    animations
}
