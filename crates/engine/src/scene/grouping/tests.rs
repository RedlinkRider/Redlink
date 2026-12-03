use super::*;

fn batch(material: usize, first_index: u32, index_count: u32) -> SceneBatch {
    SceneBatch { material, first_index, index_count }
}

#[test]
fn interleaved_materials_become_one_batch_each() {
    let mut indices = vec![0, 1, 2, 10, 11, 12, 3, 4, 5, 13, 14, 15];
    let mut batches =
        vec![batch(0, 0, 3), batch(1, 3, 3), batch(0, 6, 3), batch(1, 9, 3)];
    group_by_material(&mut indices, &mut batches, &mut []);
    assert_eq!(indices, [0, 1, 2, 3, 4, 5, 10, 11, 12, 13, 14, 15]);
    assert_eq!(batches, [batch(0, 0, 6), batch(1, 6, 6)]);
}

#[test]
fn switch_batches_stay_separate_and_follow_their_surface() {
    let mut indices = vec![0, 1, 2, 10, 11, 12, 3, 4, 5];
    let mut batches = vec![batch(0, 0, 3), batch(0, 3, 3), batch(0, 6, 3)];
    let mut switches = [SceneSwitch { line: 7, batch: 1, toggled_material: 2 }];
    group_by_material(&mut indices, &mut batches, &mut switches);
    assert_eq!(batches, [batch(0, 0, 6), batch(0, 6, 3)]);
    assert_eq!(switches[0].batch, 1);
    let switch = batches[switches[0].batch];
    let start = switch.first_index as usize;
    assert_eq!(indices[start..start + 3], [10, 11, 12]);
}

#[test]
fn every_index_is_kept() {
    let mut indices: Vec<u32> = (0..30).collect();
    let mut batches: Vec<_> =
        (0..10).map(|i| batch(i % 3, i as u32 * 3, 3)).collect();
    group_by_material(&mut indices, &mut batches, &mut []);
    let mut sorted = indices.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, (0..30).collect::<Vec<u32>>());
    assert_eq!(batches.len(), 3);
}
