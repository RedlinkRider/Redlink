//! The records of a decoded map, in the order its lumps list them.

use crate::LumpName;

#[cfg(test)]
mod tests;

/// A point in the map's horizontal coordinate plane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapVertex {
    /// East/west map coordinate.
    pub x: f64,
    /// North/south map coordinate.
    pub y: f64,
}

/// A map boundary and its optional front and back sides.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MapLinedef {
    /// Start vertex index.
    pub start: usize,
    /// End vertex index.
    pub end: usize,
    /// Front/right sidedef index.
    pub front: Option<usize>,
    /// Back/left sidedef index.
    pub back: Option<usize>,
    /// Normalized Doom linedef flags.
    pub flags: u32,
    /// Action special number as stored by the source format. Its meaning
    /// depends on the map's [`MapFormat`]; `0` means no action.
    pub special: i32,
    /// Sector tag (Doom) or first special argument (Hexen and UDMF). A
    /// classic Doom tag is the unsigned 16-bit field value, as for
    /// [`MapSector::tag`].
    pub tag: i32,
}

/// One side of a map line.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MapSidedef {
    /// Sector faced by this side.
    pub sector: usize,
    /// Horizontal texture offset in map units.
    pub x_offset: i32,
    /// Vertical texture offset in map units.
    pub y_offset: i32,
    /// Upper-wall texture, if present and representable as a classic name.
    pub upper: Option<LumpName>,
    /// Lower-wall texture, if present and representable as a classic name.
    pub lower: Option<LumpName>,
    /// Middle-wall texture, if present and representable as a classic name.
    pub middle: Option<LumpName>,
}

/// Vertical bounds of a Doom sector.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MapSector {
    /// Floor height in map units.
    pub floor_height: i32,
    /// Ceiling height in map units.
    pub ceiling_height: i32,
    /// Floor-flat lump name.
    pub floor_flat: Option<LumpName>,
    /// Ceiling-flat lump name.
    pub ceiling_flat: Option<LumpName>,
    /// Light level as stored; classic maps use `0..=255`, but the field is
    /// not range-checked.
    pub light_level: i32,
    /// Sector special number; its meaning depends on the map's rules.
    pub special: i32,
    /// Sector tag referenced by tagged line actions. A classic Doom tag is
    /// the unsigned 16-bit field value, so it equals the [`MapLinedef::tag`]
    /// that stores the same bits.
    pub tag: i32,
}

/// One BSP seg used to bound a convex subsector. `linedef: None` identifies a
/// miniseg; line-backed segs use `direction` 0 for the front side and 1 for
/// the back side.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MapSeg {
    /// Index of the seg's start vertex in the owning map's `vertices` list.
    pub start: usize,
    /// Index of the seg's end vertex in the owning map's `vertices` list.
    pub end: usize,
    /// Linedef that produced this seg; `None` marks a BSP miniseg.
    pub linedef: Option<usize>,
    /// Selected linedef side: 0 is front, 1 is back; other values do not resolve a side.
    pub direction: u16,
}

/// A validated range into the map's segs, in decoded subsector order.
/// BSP normalization preserves the source leaves' indices and may append
/// synthetic leaves after them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MapSubsector {
    /// Index of the first seg in this subsector's contiguous range.
    pub first_seg: usize,
    /// Number of segs in this subsector's range.
    pub seg_count: usize,
}

/// Child reference from a classic BSP node.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MapNodeChild {
    /// Child reference to another BSP node by index.
    Node(usize),
    /// Child reference to a subsector by index.
    Subsector(usize),
}

/// One classic BSP partition node.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MapNode {
    /// Horizontal origin coordinate of the partition, in map units.
    pub x: i32,
    /// Vertical origin coordinate of the partition, in map units.
    pub y: i32,
    /// Horizontal direction component of the partition vector.
    pub dx: i32,
    /// Vertical direction component of the partition vector.
    pub dy: i32,
    /// Child on the right side of the partition.
    pub right: MapNodeChild,
    /// Child on the left side of the partition.
    pub left: MapNodeChild,
}

/// A placed map object from an assembled map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapThing {
    /// East/west map coordinate.
    pub x: f64,
    /// North/south map coordinate.
    pub y: f64,
    /// Height above the containing floor.
    pub height: f64,
    /// Doom facing angle in degrees.
    pub angle: u16,
    /// Doom editor number; `1` is the player-one start.
    pub type_id: u16,
    /// Spawn flags in the parser-normalized Doom/Boom-MBF layout.
    pub flags: u32,
}

/// Source representation used by an assembled map.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum MapFormat {
    /// Classic Doom binary map record encoding. This does not identify which
    /// game's action numbers or campaign rules apply to the map.
    Doom,
    /// Hexen binary map records.
    Hexen,
    /// Universal Doom Map Format text records.
    Udmf,
    /// Doom 64 nested-WAD map records.
    Doom64,
    /// A newer parser format not yet named by this Redlink version.
    Unknown,
}

/// A map's lumps as plain records, in the order the lumps list them: what a
/// level is built from. Indices into each list are the map's own, so the
/// renderer and the engine agree on them.
#[derive(Clone, Debug, PartialEq)]
pub struct MapData {
    /// Map marker name, such as `E1M1` or `MAP01`.
    pub name: String,
    /// Source encoding of this map's records; it does not select gameplay rules.
    pub format: MapFormat,
    /// Whether the map comes from Strife.
    pub strife: bool,
    /// Map vertices in source lump order; indices are map-local.
    pub vertices: Vec<MapVertex>,
    /// Map linedefs in source lump order; indices are map-local.
    pub linedefs: Vec<MapLinedef>,
    /// Map sidedefs in source lump order; indices are map-local.
    pub sidedefs: Vec<MapSidedef>,
    /// Map sectors in source lump order; indices are map-local.
    pub sectors: Vec<MapSector>,
    /// BSP segs in decoded order, including any synthetic segs appended during normalization.
    pub segs: Vec<MapSeg>,
    /// Subsector ranges in decoded order; source leaf indices are preserved.
    pub subsectors: Vec<MapSubsector>,
    /// BSP nodes; the root is last.
    pub nodes: Vec<MapNode>,
    /// Placed map objects in decoded order, including player starts and other thing records.
    pub things: Vec<MapThing>,
    /// The `REJECT` lump's bytes, empty when the map has none.
    pub reject: Vec<u8>,
    /// The grid origin in the `BLOCKMAP` header, when the map has one.
    pub blockmap_origin: Option<(i16, i16)>,
}

/// Resolves the base sector represented by an ordered seg run and whether
/// later resolvable segs disagree with it.
///
/// The first seg whose linedef, direction-selected side, and sidedef resolve
/// supplies the base sector. Minisegs and segs without a usable side are
/// skipped. The input order is significant and must be the seg order from the
/// owning [`MapSubsector`]. Returns `None` when no seg resolves.
///
/// ```
/// use redlink_definitions::{
///     MapLinedef, MapSeg,
///     MapSidedef, resolve_base_subsector_sector,
/// };
///
/// let segs = [MapSeg { start: 0, end: 1, linedef: Some(0), direction: 0 }];
/// let lines = [MapLinedef {
///     start: 0, end: 1, front: Some(0), back: None, flags: 0,
///     special: 0, tag: 0,
/// }];
/// let sides = [MapSidedef {
///     sector: 0, x_offset: 0, y_offset: 0,
///     upper: None, lower: None, middle: None,
/// }];
/// assert_eq!(resolve_base_subsector_sector(&segs, &lines, &sides), Some((0, false)));
/// ```
#[must_use]
pub fn resolve_base_subsector_sector(
    segs: &[MapSeg],
    lines: &[MapLinedef],
    sidedefs: &[MapSidedef],
) -> Option<(usize, bool)> {
    let mut sectors = segs.iter().filter_map(|seg| {
        let line = lines.get(seg.linedef?)?;
        let side = match seg.direction {
            0 => line.front,
            1 => line.back,
            _ => None,
        }?;
        Some(sidedefs.get(side)?.sector)
    });
    let first = sectors.next()?;
    Some((first, sectors.any(|sector| sector != first)))
}
