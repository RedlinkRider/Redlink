//! Translucent middle textures, cut where the BSP cuts their lines, so that
//! they can be drawn in its order.

use std::collections::{BTreeMap, HashMap};

use redlink_resources::{DecodedMap, LumpName, MapVertex};

use super::buffers::MeshBuffers;
use crate::BlendOrder;

/// The part of a line's side in one leaf of the BSP.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SidePiece {
    /// Its ends as shares of the way from the side's left end to its right.
    pub(super) ends: [f64; 2],
    pub(super) leaf: usize,
    /// Its place among the segs, which cover those after them in their leaf.
    seg: usize,
}

impl SidePiece {
    /// All of a side, in one leaf.
    pub(super) const fn whole(leaf: usize) -> Self {
        Self { ends: [0.0, 1.0], leaf, seg: 0 }
    }
}

/// A quad of a translucent texture, which has a batch of its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct BlendedQuad {
    pub(super) piece: SidePiece,
    pub(super) first_index: u32,
}

/// The pieces of both sides of `lines`, by line and side (0 front, 1 back).
/// A side without segs is one piece.
pub(super) fn side_pieces(
    map: &DecodedMap,
    vertices: &[MapVertex],
    lines: &BTreeMap<usize, Option<LumpName>>,
) -> HashMap<(usize, usize), Vec<SidePiece>> {
    let mut pieces = HashMap::<_, Vec<_>>::new();
    if lines.is_empty() {
        return pieces;
    }
    let linedefs: Vec<_> = map.linedefs().collect();
    let segs: Vec<_> = map.segs().collect();
    for (leaf, subsector) in map.subsectors().enumerate() {
        let first = subsector.first_seg;
        let segs = segs.iter().enumerate().skip(first);
        for (index, seg) in segs.take(subsector.seg_count) {
            let side = usize::from(seg.direction);
            let Some(line) =
                seg.linedef.filter(|line| lines.contains_key(line))
            else {
                continue;
            };
            let Some(linedef) = linedefs.get(line) else { continue };
            let (left, right) = if side == 0 {
                (linedef.start, linedef.end)
            } else {
                (linedef.end, linedef.start)
            };
            let corners = [left, right, seg.start, seg.end];
            let [Some(left), Some(right), Some(from), Some(to)] =
                corners.map(|corner| vertices.get(corner))
            else {
                continue;
            };
            let ends = [from, to].map(|point| share(*left, *right, *point));
            if ends[0] < ends[1] {
                let piece = SidePiece { ends, leaf, seg: index };
                pieces.entry((line, side)).or_default().push(piece);
            }
        }
    }
    for &line in lines.keys() {
        for side in [0, 1] {
            pieces
                .entry((line, side))
                .or_insert_with(|| vec![SidePiece::whole(0)]);
        }
    }
    pieces
}

/// How far along from `left` to `right` a point lies, from 0 to 1.
fn share(left: MapVertex, right: MapVertex, point: MapVertex) -> f64 {
    let (dx, dy) = (right.x - left.x, right.y - left.y);
    let along = (point.x - left.x) * dx + (point.y - left.y) * dy;
    (along / (dx * dx + dy * dy)).clamp(0.0, 1.0)
}

/// The quads of translucent textures with their batches, once walls have
/// their batches.
pub(super) fn blended_batches(mesh: &MeshBuffers) -> Vec<(SidePiece, usize)> {
    let batch = |quad: &BlendedQuad| {
        let first = quad.first_index;
        let found = mesh
            .batches
            .binary_search_by_key(&first, |batch| batch.first_index);
        Some((quad.piece, found.ok()?))
    };
    mesh.blended.iter().filter_map(batch).collect()
}

/// The order in which the batches of these pieces blend.
pub(super) fn blend_order(
    map: &DecodedMap,
    mut batches: Vec<(SidePiece, usize)>,
) -> BlendOrder {
    if batches.is_empty() {
        return BlendOrder::default();
    }
    batches.sort_by_key(|(piece, _)| piece.seg);
    let mut leaves = BTreeMap::<_, Vec<_>>::new();
    for (piece, batch) in batches {
        leaves.entry(piece.leaf).or_default().push(batch);
    }
    BlendOrder::new(&map.nodes().collect::<Vec<_>>(), &leaves)
}
