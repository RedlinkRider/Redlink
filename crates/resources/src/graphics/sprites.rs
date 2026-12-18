//! Which sprite lump shows each frame from each rotation.

use std::collections::HashMap;

use crate::LumpName;
use crate::store::{MountId, Namespace, ResourceId, ResourceStore};

/// The picture of a sprite frame seen from one rotation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SpriteRotation {
    /// The resolved image name, shared by both rotations of a paired lump.
    pub lump: LumpName,
    /// Whether the lump is drawn mirrored, as the second half of a name such
    /// as `SKELA2D8` is for frame D, rotation 8.
    pub flipped: bool,
}

/// The last sprite frame, the 29th from `A`. Source: `sprtemp`.
const LAST_FRAME: u8 = b']';

/// Every sprite lump's frames and rotations. Source: `R_InitSpriteDefs`.
#[derive(Debug, Default)]
pub(crate) struct SpriteRotations {
    /// By sprite name, frame letter and rotation, 0 for every rotation.
    rotations: HashMap<([u8; 4], u8, u8), RotationEntry>,
}

#[derive(Clone, Copy, Debug)]
struct RotationEntry {
    rotation: SpriteRotation,
    source: ResourceId,
}

impl RotationEntry {
    /// A newer WAD wins. Within one WAD, a lump that names the rotation
    /// first wins over a mirror, then the later lump wins.
    fn priority(&self) -> (MountId, bool, usize) {
        let first_half = !self.rotation.flipped;
        (self.source.mount(), first_half, self.source.entry())
    }
}

impl SpriteRotations {
    pub(crate) fn new(store: &ResourceStore) -> Self {
        let mut index = Self::default();
        for (lump, id) in store.resolved_in_namespace(Namespace::Sprites) {
            index.insert(lump, id);
        }
        index
    }

    fn insert(&mut self, lump: LumpName, source: ResourceId) {
        let bytes = lump.as_str().as_bytes();
        let Some(sprite) = bytes.first_chunk::<4>().copied() else { return };
        let halves = [(bytes.get(4..6), false), (bytes.get(6..8), true)];
        for (half, flipped) in halves {
            let Some(&[frame, rotation]) = half else { continue };
            if !(b'A'..=LAST_FRAME).contains(&frame)
                || !(b'0'..=b'8').contains(&rotation)
            {
                continue;
            }
            let key = (sprite, frame, rotation - b'0');
            let entry = RotationEntry {
                rotation: SpriteRotation { lump, flipped },
                source,
            };
            if self
                .rotations
                .get(&key)
                .is_none_or(|current| current.priority() < entry.priority())
            {
                self.rotations.insert(key, entry);
            }
        }
    }

    /// A frame's lump for `rotation`, or the one for every rotation when a
    /// newer WAD has it or the frame lacks `rotation`.
    pub(crate) fn get(
        &self,
        sprite: &str,
        frame: char,
        rotation: u8,
    ) -> Option<SpriteRotation> {
        let sprite = sprite
            .as_bytes()
            .first_chunk::<4>()?
            .map(|byte| byte.to_ascii_uppercase());
        let frame = u8::try_from(frame).ok()?.to_ascii_uppercase();
        [0, rotation]
            .into_iter()
            .filter_map(|rotation| {
                self.rotations.get(&(sprite, frame, rotation))
            })
            .max_by_key(|entry| entry.source.mount())
            .map(|entry| entry.rotation)
    }
}
