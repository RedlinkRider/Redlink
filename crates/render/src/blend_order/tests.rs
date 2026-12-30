use super::*;

/// A partition northward along `x`.
fn upright(x: i32, right: MapNodeChild, left: MapNodeChild) -> MapNode {
    MapNode { x, y: 0, dx: 0, dy: 64, right, left }
}

fn seen_from(order: &BlendOrder, x: f32) -> Vec<usize> {
    let mut batches = vec![99];
    order.far_to_near([x, 0.0], &mut batches);
    batches
}

/// Leaves 0 to 3 from west to east, parted at 0, 100 and 200.
fn row() -> [MapNode; 3] {
    let leaf = MapNodeChild::Subsector;
    [
        upright(0, leaf(1), leaf(0)),
        upright(200, leaf(3), leaf(2)),
        upright(100, MapNodeChild::Node(1), MapNodeChild::Node(0)),
    ]
}

#[test]
fn zero_length_partition_blends_the_right_child_last() {
    let leaf = MapNodeChild::Subsector;
    let node = MapNode { dy: 0, ..upright(0, leaf(1), leaf(0)) };
    let leaves = BTreeMap::from([(0, vec![5]), (1, vec![7])]);
    let order = BlendOrder::new(&[node], &leaves);
    for x in [-32.0, 0.0, 32.0] {
        assert_eq!(seen_from(&order, x), [5, 7]);
    }
}

#[test]
fn batches_come_far_to_near_from_every_leaf() {
    let leaves = (0..4).map(|leaf| (leaf, vec![leaf * 10])).collect();
    let order = BlendOrder::new(&row(), &leaves);
    assert_eq!(seen_from(&order, -50.0), [30, 20, 10, 0]);
    assert_eq!(seen_from(&order, 50.0), [30, 20, 0, 10]);
    assert_eq!(seen_from(&order, 150.0), [0, 10, 30, 20]);
    assert_eq!(seen_from(&order, 250.0), [0, 10, 20, 30]);
}

#[test]
fn the_first_batch_of_a_leaf_covers_the_others() {
    let order = BlendOrder::new(&row(), &BTreeMap::from([(2, vec![4, 5, 6])]));
    assert_eq!(seen_from(&order, 0.0), [6, 5, 4]);
}

/// What blends with sprites at these places along the row, batches by number
/// and sprites from 100.
fn with_sprites(order: &BlendOrder, eye: f32, sprites: &[f32]) -> Vec<usize> {
    let mut blended = Vec::new();
    let points = sprites.iter().map(|&x| [x, 0.0]);
    order.with_sprites([eye, 0.0], points, &mut blended);
    let number = |blended| match blended {
        Blended::Batch(batch) => batch,
        Blended::Sprite(sprite) => 100 + sprite,
    };
    blended.into_iter().map(number).collect()
}

#[test]
fn sprites_blend_between_the_batches_of_their_leaves() {
    // Leaf 2 has none, but a sprite in it still lies behind leaf 1.
    let leaves = BTreeMap::from([(0, vec![0]), (1, vec![10]), (3, vec![30])]);
    let order = BlendOrder::new(&row(), &leaves);
    let sprites = [150.0, 50.0, 250.0];
    assert_eq!(
        with_sprites(&order, -50.0, &sprites),
        [30, 102, 100, 10, 101, 0]
    );
    assert_eq!(
        with_sprites(&order, 350.0, &sprites),
        [0, 10, 101, 100, 30, 102]
    );
    assert_eq!(with_sprites(&order, -50.0, &[]), [30, 10, 0]);
}

#[test]
fn sprites_alone_blend_by_distance() {
    let order = BlendOrder::default();
    assert_eq!(
        with_sprites(&order, 0.0, &[-10.0, 30.0, 20.0]),
        [101, 102, 100]
    );
    let one = BlendOrder::new(&[], &BTreeMap::from([(0, vec![4])]));
    assert_eq!(with_sprites(&one, 0.0, &[5.0, 9.0]), [4, 101, 100]);
}

#[test]
fn a_map_that_leads_back_to_itself_still_ends() {
    let node = upright(0, MapNodeChild::Node(0), MapNodeChild::Subsector(0));
    let order = BlendOrder::new(&[node], &BTreeMap::from([(0, vec![4])]));
    assert!(with_sprites(&order, 9.0, &[5.0]).contains(&100));
}

#[test]
fn only_partitions_between_batches_are_kept() {
    let ends = BTreeMap::from([(0, vec![1]), (3, vec![2])]);
    let order = BlendOrder::new(&row(), &ends);
    assert_eq!(order.partitions.len(), 1);
    assert_eq!(seen_from(&order, 0.0), [2, 1]);
    let one = BlendOrder::new(&row(), &BTreeMap::from([(3, vec![2])]));
    assert_eq!(one.partitions, []);
    assert_eq!(seen_from(&one, 0.0), [2]);
    let none = BlendOrder::new(&row(), &BTreeMap::new());
    assert!(none.is_empty());
    assert!(seen_from(&none, 0.0).is_empty());
}

#[test]
fn a_map_of_one_leaf_needs_no_nodes() {
    let order = BlendOrder::new(&[], &BTreeMap::from([(0, vec![3])]));
    assert_eq!(seen_from(&order, 0.0), [3]);
    assert!(order.fits(4));
    assert!(!order.fits(3));
}
