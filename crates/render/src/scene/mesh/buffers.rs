//! The geometry of a scene while it is being built.

use super::translucent::BlendedQuad;
use super::{
    SceneBatch, SceneError, SceneMaterial, ScenePlaneBatch, SceneVertex,
};

/// Indices of one quad.
pub(super) const QUAD_INDICES: u32 = 6;

#[derive(Debug, Default)]
pub(super) struct MeshBuffers {
    /// Batch and far edge in world XZ for each view-dependent step.
    pub(super) step_edges: Vec<(usize, [f32; 4])>,
    pub(super) vertices: Vec<SceneVertex>,
    /// Triangles, as indices into `vertices`.
    pub(super) indices: Vec<u32>,
    pub(super) materials: Vec<SceneMaterial>,
    /// Contiguous ranges of `indices`, each with one material.
    pub(super) batches: Vec<SceneBatch>,
    /// The batches of floors whose flat can change.
    pub(super) plane_batches: Vec<ScenePlaneBatch>,
    /// The quads of translucent textures.
    pub(super) blended: Vec<BlendedQuad>,
}

impl MeshBuffers {
    pub(super) fn material_index(&mut self, material: SceneMaterial) -> usize {
        material_index(&mut self.materials, material)
    }

    /// Appends two triangles, given as bottom-left, bottom-right, top-right
    /// and top-left corners, and returns their first index.
    pub(super) fn push_quad(
        &mut self,
        corners: [SceneVertex; 4],
    ) -> Result<u32, SceneError> {
        let first_index = to_index(self.indices.len())?;
        let base = to_index(self.vertices.len())?;
        base.checked_add(3).ok_or(SceneError::TooManyVertices)?;
        self.vertices.extend(corners);
        self.indices.extend([
            base,
            base + 1,
            base + 2,
            base,
            base + 2,
            base + 3,
        ]);
        Ok(first_index)
    }

    /// Adds a batch of its own for the indices from `first_index` on.
    pub(super) fn push_batch(
        &mut self,
        material: usize,
        first_index: u32,
    ) -> Result<(), SceneError> {
        let index_count = to_index(self.indices.len())? - first_index;
        self.batches.push(SceneBatch { material, first_index, index_count });
        Ok(())
    }

    /// Adds the indices from `first_index` on to the last batch, or to a new
    /// one when that has another material.
    pub(super) fn extend_batch(
        &mut self,
        material: usize,
        first_index: u32,
    ) -> Result<(), SceneError> {
        let added = to_index(self.indices.len())? - first_index;
        match self.batches.last_mut() {
            Some(last) if last.material == material => {
                last.index_count = last
                    .index_count
                    .checked_add(added)
                    .ok_or(SceneError::TooManyVertices)?;
                Ok(())
            }
            _ => self.push_batch(material, first_index),
        }
    }
}

/// Position of `material` in `materials`, where it is added if missing.
pub(super) fn material_index(
    materials: &mut Vec<SceneMaterial>,
    material: SceneMaterial,
) -> usize {
    materials.iter().position(|item| *item == material).unwrap_or_else(|| {
        materials.push(material);
        materials.len() - 1
    })
}

pub(super) fn to_index(position: usize) -> Result<u32, SceneError> {
    u32::try_from(position).map_err(|_| SceneError::TooManyVertices)
}
