//! The order in which translucent surfaces blend: far to near, as the BSP
//! of their map has them.

use std::collections::BTreeMap;

use redlink_resources::{MapNode, MapNodeChild};

/// Which translucent batches of a scene lie behind which, seen from anywhere.
///
/// It keeps only the partitions of the map's BSP that separate leaves with
/// such batches, so a map without them costs nothing. Source of the order:
/// `R_RenderBSPNode` and `R_DrawMasked`.
///
/// ```
/// use std::collections::BTreeMap;
///
/// use redlink_render::BlendOrder;
/// use redlink_resources::{MapNode, MapNodeChild};
///
/// // A partition northward along x = 0, with leaf 0 on its right, east side.
/// let node = MapNode {
///     x: 0,
///     y: 0,
///     dx: 0,
///     dy: 64,
///     right: MapNodeChild::Subsector(0),
///     left: MapNodeChild::Subsector(1),
/// };
/// // Batch 5 is in the east and batch 7 in the west.
/// let order = BlendOrder::new(&[node], &BTreeMap::from([(0, vec![5]), (1, vec![7])]));
///
/// let mut batches = Vec::new();
/// order.far_to_near([32.0, 0.0], &mut batches);
/// assert_eq!(batches, [7, 5]);
/// order.far_to_near([-32.0, 0.0], &mut batches);
/// assert_eq!(batches, [5, 7]);
///
/// // With no direction, the right child covers the left from either side.
/// let node = MapNode { dy: 0, ..node };
/// let order = BlendOrder::new(&[node], &BTreeMap::from([(0, vec![5]), (1, vec![7])]));
/// order.far_to_near([-32.0, 0.0], &mut batches);
/// assert_eq!(batches, [7, 5]);
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlendOrder {
    root: Child,
    partitions: Vec<Partition>,
    /// The batches of every leaf that has any, nearest first.
    leaves: Vec<Vec<usize>>,
    /// Every partition of the map, to find what is near a sprite; none if
    /// nothing is translucent.
    map: Vec<MapPartition>,
}

/// What blends over the scene: one of its batches or a sprite, by index.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Blended {
    Batch(usize),
    Sprite(usize),
}

/// A partition line of the map's BSP.
#[derive(Clone, Copy, Debug, PartialEq)]
struct MapPartition {
    start: [f64; 2],
    direction: [f64; 2],
    right: MapSide,
    left: MapSide,
}

/// One side of a partition line.
#[derive(Clone, Copy, Debug, PartialEq)]
struct MapSide {
    /// The next partition; `None` for a leaf.
    partition: Option<usize>,
    /// The batches on this side.
    batches: Child,
}

/// A partition line of the BSP that has batches on both sides.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Partition {
    start: [f64; 2],
    direction: [f64; 2],
    right: Child,
    left: Child,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum Child {
    /// Nothing translucent.
    #[default]
    Empty,
    Partition(usize),
    Leaf(usize),
}

impl BlendOrder {
    /// The order of the batches in `leaves`: those of each subsector with any,
    /// by its index in the map. In one leaf, a batch covers those after it.
    /// `nodes` are the map's. See the [example](Self).
    #[must_use]
    pub fn new(
        nodes: &[MapNode],
        leaves: &BTreeMap<usize, Vec<usize>>,
    ) -> Self {
        let mut order = Self::default();
        if leaves.is_empty() {
            return order;
        }
        let mut leaf_children = BTreeMap::new();
        for (&leaf, batches) in leaves {
            leaf_children.insert(leaf, Child::Leaf(order.leaves.len()));
            order.leaves.push(batches.clone());
        }
        let mut kept = vec![Child::Empty; nodes.len()];
        let resolve = |child: MapNodeChild, kept: &[Child]| match child {
            MapNodeChild::Subsector(leaf) => leaf_children.get(&leaf).copied(),
            MapNodeChild::Node(node) => kept.get(node).copied(),
        };
        // Parents come first in `parents_first`, so children are settled
        // before the node above them.
        for index in parents_first(nodes).into_iter().rev() {
            let Some(node) = nodes.get(index) else { continue };
            let [right, left] = [node.right, node.left]
                .map(|child| resolve(child, &kept).unwrap_or_default());
            let child = match (right, left) {
                (only, Child::Empty) | (Child::Empty, only) => only,
                (right, left) => {
                    order.partitions.push(Partition {
                        start: [node.x, node.y].map(f64::from),
                        direction: [node.dx, node.dy].map(f64::from),
                        right,
                        left,
                    });
                    Child::Partition(order.partitions.len() - 1)
                }
            };
            if let Some(slot) = kept.get_mut(index) {
                *slot = child;
            }
        }
        order.root = resolve(root(nodes), &kept).unwrap_or_default();
        let side = |child| MapSide {
            partition: match child {
                MapNodeChild::Node(node) => Some(node),
                MapNodeChild::Subsector(_) => None,
            },
            batches: resolve(child, &kept).unwrap_or_default(),
        };
        order.map = nodes
            .iter()
            .map(|node| MapPartition {
                start: [node.x, node.y].map(f64::from),
                direction: [node.dx, node.dy].map(f64::from),
                right: side(node.right),
                left: side(node.left),
            })
            .collect();
        order
    }

    /// Whether nothing is translucent. See the [example](Self).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.root == Child::Empty
    }

    /// Replaces `batches` with every batch, those farther from `eye`, a point
    /// on the map, first. At a zero-length partition the left child's
    /// batches always precede the right child's. See the [example](Self).
    pub fn far_to_near(&self, eye: [f32; 2], batches: &mut Vec<usize>) {
        batches.clear();
        self.extend_far_to_near(self.root, eye.map(f64::from), |batch| {
            batches.push(batch);
        });
    }

    /// Replaces `blended` with every batch and the sprites at these points of
    /// the map, those farther from `eye` first. The sprites of a leaf cover
    /// its batches, whose walls all face into it.
    pub(crate) fn with_sprites(
        &self,
        eye: [f32; 2],
        sprites: impl Iterator<Item = [f32; 2]>,
        blended: &mut Vec<Blended>,
    ) {
        blended.clear();
        let eye = eye.map(f64::from);
        let distance = |[x, y]: [f64; 2]| (x - eye[0]).hypot(y - eye[1]);
        let mut sprites: Vec<_> =
            sprites.map(|point| point.map(f64::from)).enumerate().collect();
        sprites.sort_by(|(_, a), (_, b)| distance(*b).total_cmp(&distance(*a)));
        // A map has no more partitions one below another than in total; more
        // would mean a damaged map that leads back to itself.
        let mut steps_left = self.map.len().saturating_mul(sprites.len());
        let top = MapSide {
            partition: self.map.len().checked_sub(1),
            batches: self.root,
        };
        let mut pending = vec![(top, sprites)];
        while let Some((side, sprites)) = pending.pop() {
            let partition = side
                .partition
                .and_then(|index| self.map.get(index))
                .filter(|_| {
                    let both =
                        !sprites.is_empty() && side.batches != Child::Empty;
                    both && steps_left > 0
                });
            let Some(partition) = partition else {
                self.extend_far_to_near(side.batches, eye, |batch| {
                    blended.push(Blended::Batch(batch));
                });
                let sprites = sprites.into_iter();
                blended
                    .extend(sprites.map(|(index, _)| Blended::Sprite(index)));
                continue;
            };
            steps_left -= 1;
            let is_right = |point| {
                right_is_near(point, partition.start, partition.direction)
            };
            let (right, left) =
                sprites.into_iter().partition(|(_, point)| is_right(*point));
            let right = (partition.right, right);
            let left = (partition.left, left);
            // The last is taken first.
            pending.extend(if is_right(eye) {
                [right, left]
            } else {
                [left, right]
            });
        }
    }

    /// Hands every batch from `top` down to `push`, those farther from `eye`
    /// first.
    fn extend_far_to_near(
        &self,
        top: Child,
        eye: [f64; 2],
        mut push: impl FnMut(usize),
    ) {
        let mut pending = vec![top];
        while let Some(child) = pending.pop() {
            match child {
                Child::Empty => {}
                Child::Leaf(leaf) => {
                    let leaf = self.leaves.get(leaf).into_iter().flatten();
                    leaf.rev().copied().for_each(&mut push);
                }
                Child::Partition(index) => {
                    let Some(partition) = self.partitions.get(index) else {
                        continue;
                    };
                    let right = right_is_near(
                        eye,
                        partition.start,
                        partition.direction,
                    );
                    let (near, far) = if right {
                        (partition.right, partition.left)
                    } else {
                        (partition.left, partition.right)
                    };
                    pending.extend([near, far]);
                }
            }
        }
    }

    /// Whether every batch is one of the first `count`.
    pub(crate) fn fits(&self, count: usize) -> bool {
        self.leaves.iter().flatten().all(|batch| *batch < count)
    }
}

/// Which child the front-to-back BSP walk visits first.
pub(crate) fn right_is_near(
    [x, y]: [f64; 2],
    [start_x, start_y]: [f64; 2],
    [dx, dy]: [f64; 2],
) -> bool {
    // QUIRK: R_PointOnSide always returns side 0 for a zero-length partition.
    (x - start_x) * dy - (y - start_y) * dx > 0.0 || (dx == 0.0 && dy == 0.0)
}

/// The last node, or the only leaf of a map without nodes.
fn root(nodes: &[MapNode]) -> MapNodeChild {
    let last = nodes.len().checked_sub(1);
    last.map_or(MapNodeChild::Subsector(0), MapNodeChild::Node)
}

/// Every node reachable from the root, each once and after its parent.
fn parents_first(nodes: &[MapNode]) -> Vec<usize> {
    let mut order = Vec::new();
    let mut seen = vec![false; nodes.len()];
    let mut pending = vec![root(nodes)];
    while let Some(child) = pending.pop() {
        let MapNodeChild::Node(index) = child else { continue };
        let (Some(node), Some(seen)) = (nodes.get(index), seen.get_mut(index))
        else {
            continue;
        };
        if !std::mem::replace(seen, true) {
            order.push(index);
            pending.extend([node.right, node.left]);
        }
    }
    order
}

#[cfg(test)]
mod tests;
