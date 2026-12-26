//! Orders scene geometry by material, so that each material is one batch
//! and the renderer issues one draw call per material, and splits each
//! batch into clusters by map cell, so that view culling can skip them.

use super::translucent::SidePiece;
use super::{
    SceneBatch, SceneCluster, ScenePlane, ScenePlaneBatch, SceneSwitch,
    SceneVertex,
};

/// Side of the square map cells that clusters are split by, in map units.
pub(super) const CLUSTER_CELL: f32 = 1024.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
enum MaterialOwner {
    Static,
    Plane(ScenePlane),
    Switch,
    Blended,
}

/// Rewrites `indices` so the batches of each material are contiguous and
/// merges them. Switch batches stay separate, since a switch press changes
/// only its own surface's material, and `blended` ones, since their order
/// changes with the view; both are updated to the new batch order. Order within a material is kept. Batches whose range lies outside
/// `indices` are dropped.
pub(super) fn group_by_material(
    indices: &mut Vec<u32>,
    batches: &mut Vec<SceneBatch>,
    switches: &mut [SceneSwitch],
    blended: &mut [(SidePiece, usize)],
    planes: &mut Vec<ScenePlaneBatch>,
) {
    let mut owners = vec![MaterialOwner::Static; batches.len()];
    for changing in planes.iter() {
        if let Some(owner) = owners.get_mut(changing.batch) {
            *owner = MaterialOwner::Plane(changing.plane);
        }
    }
    for (_, batch) in blended.iter() {
        if let Some(owner) = owners.get_mut(*batch) {
            *owner = MaterialOwner::Blended;
        }
    }
    for switch in switches.iter() {
        if let Some(owner) = owners.get_mut(switch.batch) {
            *owner = MaterialOwner::Switch;
        }
    }
    let mut order: Vec<usize> = (0..batches.len()).collect();
    order.sort_by_key(|&batch| {
        let material = batches.get(batch).map(|batch| batch.material);
        (material, owners.get(batch).copied())
    });

    let mut grouped_indices = Vec::with_capacity(indices.len());
    let mut grouped: Vec<SceneBatch> = Vec::new();
    let mut new_position = vec![None; batches.len()];
    let mut last_owner = None;
    for old in order {
        let Some(batch) = batches.get(old).copied() else { continue };
        let start = batch.first_index as usize;
        let Some(range) =
            indices.get(start..start + batch.index_count as usize)
        else {
            continue;
        };
        let Ok(first_index) = u32::try_from(grouped_indices.len()) else {
            continue;
        };
        grouped_indices.extend_from_slice(range);
        let owner = owners.get(old).copied();
        match grouped.last_mut() {
            Some(last)
                if owner == last_owner
                    && !matches!(
                        owner,
                        Some(MaterialOwner::Switch | MaterialOwner::Blended)
                    )
                    && last.material == batch.material =>
            {
                last.index_count += batch.index_count;
            }
            _ => grouped.push(SceneBatch { first_index, ..batch }),
        }
        last_owner = owner;
        if let Some(slot) = new_position.get_mut(old) {
            *slot = grouped.len().checked_sub(1);
        }
    }
    for (_, batch) in blended.iter_mut() {
        if let Some(Some(position)) = new_position.get(*batch) {
            *batch = *position;
        }
    }
    for switch in switches.iter_mut() {
        if let Some(Some(batch)) = new_position.get(switch.batch) {
            switch.batch = *batch;
        }
    }
    planes.retain_mut(|changing| {
        let Some(Some(batch)) = new_position.get(changing.batch) else {
            return false;
        };
        changing.batch = *batch;
        true
    });
    planes.sort_unstable_by_key(|changing| changing.batch);
    planes.dedup_by_key(|changing| changing.batch);
    *indices = grouped_indices;
    *batches = grouped;
}

/// Reorders the triangles of each batch by the map cell holding their
/// centre and returns one cluster per cell and batch. Cells are ordered
/// along a Z-order curve, so clusters next to each other in index order
/// tend to be near each other on the map and can be drawn as one range.
pub(super) fn cluster_by_cell(
    indices: &mut [u32],
    batches: &[SceneBatch],
    vertices: &[SceneVertex],
) -> Vec<SceneCluster> {
    let positions: Vec<[f32; 2]> = vertices
        .iter()
        .map(|vertex| [vertex.position.x, vertex.position.z])
        .collect();
    let position = |index: &u32| positions.get(*index as usize).copied();
    let mut clusters = Vec::new();
    let mut keyed: Vec<(u32, [u32; 3])> = Vec::new();
    for (batch_index, batch) in batches.iter().enumerate() {
        let start = batch.first_index as usize;
        let Some(range) =
            indices.get_mut(start..start + batch.index_count as usize)
        else {
            continue;
        };
        let (triangles, _) = range.as_chunks_mut::<3>();
        keyed.clear();
        keyed.extend(triangles.iter().map(|triangle| {
            let mut centre = [0.0; 2];
            for corner in triangle.iter().filter_map(position) {
                centre[0] += corner[0] / 3.0;
                centre[1] += corner[1] / 3.0;
            }
            (cell_key(centre), *triangle)
        }));
        // Stable, so triangles within a cell keep their order.
        keyed.sort_by_key(|(key, _)| *key);
        for (slot, (_, triangle)) in triangles.iter_mut().zip(&keyed) {
            *slot = *triangle;
        }
        for run in keyed.chunk_by(|left, right| left.0 == right.0) {
            let mut min = [f32::INFINITY; 2];
            let mut max = [f32::NEG_INFINITY; 2];
            for [x, z] in run
                .iter()
                .flat_map(|(_, triangle)| triangle)
                .filter_map(position)
            {
                let ([low_x, low_z], [high_x, high_z]) = (min, max);
                min = [low_x.min(x), low_z.min(z)];
                max = [high_x.max(x), high_z.max(z)];
            }
            let first = clusters
                .last()
                .filter(|last: &&SceneCluster| last.batch == batch_index)
                .map_or(batch.first_index, |last| {
                    last.first_index + last.index_count
                });
            clusters.push(SceneCluster {
                batch: batch_index,
                first_index: first,
                index_count: run.len() as u32 * 3,
                min,
                max,
            });
        }
    }
    clusters
}

/// Z-order key of the map cell holding a world X and Z position.
fn cell_key(position: [f32; 2]) -> u32 {
    let [x, z] = position.map(|coordinate| {
        // Map coordinates are 16-bit, so every cell fits in 16 bits.
        let cell = (coordinate / CLUSTER_CELL).floor() as i32;
        (cell.clamp(-0x8000, 0x7fff) + 0x8000) as u32
    });
    spread_bits(x) | spread_bits(z) << 1
}

/// Moves bit `n` of a 16-bit value to bit `2n`.
fn spread_bits(value: u32) -> u32 {
    let mut value = value & 0xffff;
    value = (value | value << 8) & 0x00ff_00ff;
    value = (value | value << 4) & 0x0f0f_0f0f;
    value = (value | value << 2) & 0x3333_3333;
    (value | value << 1) & 0x5555_5555
}

#[cfg(test)]
mod tests;
