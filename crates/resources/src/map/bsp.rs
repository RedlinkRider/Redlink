//! Shared normalization of the classic BSP consumed by gameplay and rendering.

use crustywad::map::{Map, MapFormat};

use super::{MapNode, MapNodeChild, MapSeg, MapSubsector, map_node_child};

#[derive(Clone, Debug)]
pub(super) struct ClassicBsp {
    pub(super) segs: Vec<MapSeg>,
    pub(super) subsectors: Vec<MapSubsector>,
    pub(super) nodes: Vec<MapNode>,
}

impl ClassicBsp {
    pub(super) fn new(map: &Map) -> Self {
        let mut bsp = Self {
            segs: map
                .segs()
                .iter()
                .map(|seg| MapSeg {
                    start: seg.start.0,
                    end: seg.end.0,
                    linedef: seg.linedef.map(|line| line.0),
                    direction: seg.direction,
                })
                .collect(),
            subsectors: map
                .subsectors()
                .iter()
                .map(|leaf| MapSubsector {
                    first_seg: leaf.segs.start,
                    seg_count: leaf.segs.len(),
                })
                .collect(),
            nodes: map
                .nodes()
                .iter()
                // TODO: Carry child bounding boxes into the renderer's BSP
                // visibility traversal when the culling strategy is selected.
                .map(|node| MapNode {
                    x: node.x,
                    y: node.y,
                    dx: node.dx,
                    dy: node.dy,
                    right: map_node_child(node.right),
                    left: map_node_child(node.left),
                })
                .collect(),
        };
        if map.format() == MapFormat::Doom {
            bsp.repair_strips(map);
        }
        bsp
    }

    fn repair_strips(&mut self, map: &Map) {
        let original_node_count = self.nodes.len();
        for (index, node) in map.nodes().iter().enumerate() {
            for (right, child, bbox) in [
                (true, map_node_child(node.right), node.right_bbox),
                (false, map_node_child(node.left), node.left_bbox),
            ] {
                let MapNodeChild::Subsector(leaf) = child else { continue };
                let Some(subsector) = map.subsectors().get(leaf) else {
                    continue;
                };
                let Some([first, second]) =
                    self.segs.get(subsector.segs.clone())
                else {
                    continue;
                };
                let Some((axis, caps)) =
                    Strip::new(map, [*first, *second], bbox)
                        .and_then(|strip| strip.end_caps(map))
                else {
                    continue;
                };
                let mut inside = child;
                for cap in caps {
                    let exterior =
                        MapNodeChild::Subsector(self.subsectors.len());
                    self.subsectors.push(MapSubsector {
                        first_seg: self.segs.len(),
                        seg_count: 1,
                    });
                    self.segs.push(cap.seg);
                    let split = MapNodeChild::Node(self.nodes.len());
                    self.nodes.push(axis.partition(cap, exterior, inside));
                    inside = split;
                }
                if let Some(parent) = self.nodes.get_mut(index) {
                    if right {
                        parent.right = inside;
                    } else {
                        parent.left = inside;
                    }
                }
            }
        }
        // Keep original node indices stable and place the repaired root last.
        if self.nodes.len() > original_node_count
            && let Some(root) = original_node_count
                .checked_sub(1)
                .and_then(|index| self.nodes.get(index))
                .copied()
        {
            self.nodes.push(root);
        }
    }
}

#[derive(Clone, Copy)]
enum Axis {
    X,
    Y,
}

impl Axis {
    fn coordinates(self, x: f64, y: f64) -> (f64, f64) {
        match self {
            Self::X => (x, y),
            Self::Y => (y, x),
        }
    }

    fn partition(
        self,
        cap: Cap,
        right: MapNodeChild,
        left: MapNodeChild,
    ) -> MapNode {
        let (x, y, dx, dy) = match self {
            Self::X => (cap.position, 0, 0, cap.sign),
            Self::Y => (0, cap.position, -cap.sign, 0),
        };
        MapNode { x, y, dx, dy, right, left }
    }
}

struct Strip {
    axis: Axis,
    outer: MapSeg,
    inner_sector: usize,
    exterior_sector: usize,
    inner_cross: f64,
}

struct Cap {
    position: i32,
    sign: i32,
    seg: MapSeg,
}

impl Strip {
    fn new(
        map: &Map,
        [first, second]: [MapSeg; 2],
        bbox: [i32; 4],
    ) -> Option<Self> {
        let [top, bottom, left, right] = bbox;
        let (axis, low, high, cross_low, cross_high) =
            match (right.checked_sub(left)?, top.checked_sub(bottom)?) {
                (length, 1) if length > 1 => {
                    (Axis::X, left, right, bottom, top)
                }
                (1, length) if length > 1 => {
                    (Axis::Y, bottom, top, left, right)
                }
                _ => return None,
            };
        for [outer, inner] in [[first, second], [second, first]] {
            let point = |vertex| {
                let vertex: &crustywad::map::MapVertex =
                    map.vertices().get(vertex)?;
                Some(axis.coordinates(vertex.x, vertex.y))
            };
            let (a, cross) = point(outer.start)?;
            let (b, end_cross) = point(outer.end)?;
            let (c, inner_cross) = point(inner.start)?;
            let (d, inner_end_cross) = point(inner.end)?;
            if a.min(b) != f64::from(low)
                || a.max(b) != f64::from(high)
                || c.min(d) <= a.min(b)
                || c.max(d) >= a.max(b)
                || (b - a) * (d - c) >= 0.0
                || cross != end_cross
                || inner_cross != inner_end_cross
                || cross.min(inner_cross) != f64::from(cross_low)
                || cross.max(inner_cross) != f64::from(cross_high)
            {
                continue;
            }
            // Both segs must face into the strip.
            let interior_on_right = (b > a) == (inner_cross < cross);
            if interior_on_right != matches!(axis, Axis::X) {
                continue;
            }
            let (inner_sector, exterior_sector) = seg_sectors(map, outer)?;
            let (other_inner, inset_sector) = seg_sectors(map, inner)?;
            if inner_sector != other_inner
                || inner_sector == exterior_sector
                || inset_sector == exterior_sector
                || inset_sector == inner_sector
            {
                continue;
            }
            return Some(Self {
                axis,
                outer,
                inner_sector,
                exterior_sector,
                inner_cross,
            });
        }
        None
    }

    fn end_caps(&self, map: &Map) -> Option<(Axis, [Cap; 2])> {
        let first = self.cap(map, self.outer.start, self.outer.end)?;
        let second = self.cap(map, self.outer.end, self.outer.start)?;
        Some((self.axis, [first, second]))
    }

    fn cap(&self, map: &Map, vertex: usize, opposite: usize) -> Option<Cap> {
        let point = map.vertices().get(vertex)?;
        let other = map.vertices().get(opposite)?;
        let (along, cross) = self.axis.coordinates(point.x, point.y);
        let (other_along, _) = self.axis.coordinates(other.x, other.y);
        let sign = if along < other_along { -1 } else { 1 };
        let mut cap = None;
        for (index, line) in map.linedefs().iter().enumerate() {
            let (end, direction) = if line.start.0 == vertex {
                (line.end.0, 0)
            } else if line.end.0 == vertex {
                (line.start.0, 1)
            } else {
                continue;
            };
            let end_point = map.vertices().get(end)?;
            let (end_along, end_cross) =
                self.axis.coordinates(end_point.x, end_point.y);
            // The authored wall must extend through the band and separate
            // exactly the trim and the exterior. Orient its seg outward.
            if end_along != along
                || (end_cross - self.inner_cross) * (self.inner_cross - cross)
                    <= 0.0
            {
                continue;
            }
            let forward_faces_exterior = ((end_cross > cross) == (sign > 0))
                == matches!(self.axis, Axis::X);
            let seg = if forward_faces_exterior {
                MapSeg { start: vertex, end, linedef: Some(index), direction }
            } else {
                MapSeg {
                    start: end,
                    end: vertex,
                    linedef: Some(index),
                    direction: 1 - direction,
                }
            };
            if seg_sectors(map, seg)
                == Some((self.exterior_sector, self.inner_sector))
            {
                if cap.is_some() {
                    return None;
                }
                cap = Some(Cap { position: along as i32, sign, seg });
            }
        }
        cap
    }
}

fn seg_sectors(map: &Map, seg: MapSeg) -> Option<(usize, usize)> {
    let line = map.linedefs().get(seg.linedef?)?;
    let sector = |side: Option<crustywad::map::SidedefIdx>| {
        Some(map.sidedefs().get(side?.0)?.sector.0)
    };
    let front = sector(line.right)?;
    let back = sector(line.left)?;
    match seg.direction {
        0 => Some((front, back)),
        1 => Some((back, front)),
        _ => None,
    }
}
