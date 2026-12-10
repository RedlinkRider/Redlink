//! Which sprite lump shows each frame from each rotation.

use std::collections::HashMap;

use crate::LumpName;
use crate::store::{Namespace, ResourceStore};

/// The picture of a sprite frame seen from one rotation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SpriteRotation {
    pub lump: LumpName,
    /// Whether the lump is drawn mirrored, as the second half of a name such
    /// as `SKELA2D8` is for frame D, rotation 8.
    pub flipped: bool,
}

/// Every sprite lump's frames and rotations. Source: `R_InitSpriteDefs`.
#[derive(Debug, Default)]
pub(crate) struct SpriteRotations {
    /// By sprite name, frame letter and rotation, 0 for every rotation;
    /// with whether the entry came from the first half of a lump name.
    rotations: HashMap<([u8; 4], u8, u8), (SpriteRotation, bool)>,
}

impl SpriteRotations {
    pub(crate) fn new(store: &ResourceStore) -> Self {
        let mut index = Self::default();
        for (lump, _) in store.resolved_in_namespace(Namespace::Sprites) {
            index.insert(lump);
        }
        index
    }

    fn insert(&mut self, lump: LumpName) {
        let bytes = lump.as_str().as_bytes();
        let Some(sprite) = bytes.first_chunk::<4>().copied() else { return };
        let halves = [(bytes.get(4..6), false), (bytes.get(6..8), true)];
        for (half, flipped) in halves {
            let Some(&[frame, rotation]) = half else { continue };
            if !frame.is_ascii_uppercase() || !(b'0'..=b'8').contains(&rotation)
            {
                continue;
            }
            let key = (sprite, frame, rotation - b'0');
            let entry = (SpriteRotation { lump, flipped }, !flipped);
            // A lump that names the rotation first wins over a mirror.
            if self.rotations.get(&key).is_none_or(|(_, first)| !first) {
                self.rotations.insert(key, entry);
            }
        }
    }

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
        self.rotations
            .get(&(sprite, frame, rotation))
            .or_else(|| self.rotations.get(&(sprite, frame, 0)))
            .map(|(rotation, _)| *rotation)
    }
}
