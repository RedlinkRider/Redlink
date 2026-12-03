//! Orders scene geometry by material, so that each material is one batch
//! and the renderer issues one draw call per material.

use super::{SceneBatch, SceneSwitch};

/// Rewrites `indices` so the batches of each material are contiguous and
/// merges them. Switch batches stay separate, since a switch press changes
/// only its own surface's material; `switches` are updated to the new batch
/// order. Order within a material is kept. Batches whose range lies outside
/// `indices` are dropped.
pub(super) fn group_by_material(
    indices: &mut Vec<u32>,
    batches: &mut Vec<SceneBatch>,
    switches: &mut [SceneSwitch],
) {
    let mut is_switch = vec![false; batches.len()];
    for switch in switches.iter() {
        if let Some(flag) = is_switch.get_mut(switch.batch) {
            *flag = true;
        }
    }
    let switch_batch = |batch: usize| is_switch.get(batch) == Some(&true);
    let mut order: Vec<usize> = (0..batches.len()).collect();
    order.sort_by_key(|&batch| {
        let material = batches.get(batch).map(|batch| batch.material);
        (material, switch_batch(batch))
    });

    let mut grouped_indices = Vec::with_capacity(indices.len());
    let mut grouped: Vec<SceneBatch> = Vec::new();
    let mut new_position = vec![None; batches.len()];
    let mut last_merges = false;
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
        let merges = !switch_batch(old);
        match grouped.last_mut() {
            Some(last)
                if last_merges && merges && last.material == batch.material =>
            {
                last.index_count += batch.index_count;
            }
            _ => grouped.push(SceneBatch { first_index, ..batch }),
        }
        last_merges = merges;
        if let Some(slot) = new_position.get_mut(old) {
            *slot = grouped.len().checked_sub(1);
        }
    }
    for switch in switches.iter_mut() {
        if let Some(Some(batch)) = new_position.get(switch.batch) {
            switch.batch = *batch;
        }
    }
    *indices = grouped_indices;
    *batches = grouped;
}

#[cfg(test)]
mod tests;
