//! Renderer-neutral access to strictly assembled Doom maps.

use crustywad::map::{Map, TextureRef};

use crate::LumpName;

mod bsp;
mod decode;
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
    /// depends on [`DecodedMap::format`]; `0` means no action.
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
    pub start: usize,
    pub end: usize,
    pub linedef: Option<usize>,
    pub direction: u16,
}

/// A validated range into [`DecodedMap::segs`], in decoded subsector order.
/// BSP normalization preserves the source leaves' indices and may append
/// synthetic leaves after them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MapSubsector {
    pub first_seg: usize,
    pub seg_count: usize,
}

/// Child reference from a classic BSP node.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MapNodeChild {
    Node(usize),
    Subsector(usize),
}

/// One classic BSP partition node.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MapNode {
    pub x: i32,
    pub y: i32,
    pub dx: i32,
    pub dy: i32,
    pub right: MapNodeChild,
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

/// A validated, assembled map graph independent of GPU state and gameplay.
///
/// The parser representation remains private so Redlink can expose consumers
/// incrementally without making a third-party graph part of its public API.
#[derive(Debug, Clone)]
pub struct DecodedMap {
    inner: Map,
    bsp: bsp::ClassicBsp,
    /// Original map marker and data-lump bytes, kept so normalization by the
    /// parser cannot erase source fields before a later feature can consume
    /// them. TODO: Decode retained Hexen thing-class/dormant flags; add
    /// Doom 64 lighting, render leaves and macros; and route retained GL node
    /// and BLOCKMAP data to rendering or gameplay when their consumers are
    /// implemented.
    source_lumps: Vec<RawMapLump>,
}

/// Original bytes for one lump in a decoded map group.
#[derive(Debug, Clone)]
pub struct RawMapLump {
    name: String,
    bytes: Vec<u8>,
}

impl RawMapLump {
    pub(crate) fn new(name: String, bytes: Vec<u8>) -> Self {
        Self { name, bytes }
    }

    /// Original directory name for this map lump.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Original bytes, before format-specific record normalization.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

impl DecodedMap {
    /// Original bytes of the map marker and its complete data-lump group.
    ///
    /// These bytes remain available alongside normalized records so future
    /// format features can recover fields a current parser projection does
    /// not yet expose.
    pub fn source_lumps(&self) -> impl ExactSizeIterator<Item = &RawMapLump> {
        self.source_lumps.iter()
    }

    /// UDMF namespace declared by this map, when it uses UDMF encoding.
    #[must_use]
    pub fn namespace(&self) -> Option<&str> {
        self.inner.namespace()
    }

    /// Map marker name, such as `E1M1` or `MAP01`.
    #[must_use]
    pub fn name(&self) -> &str {
        self.inner.name()
    }

    /// Whether the parser identified Strife data, whose maps share the
    /// classic Doom layout but not its special numbering.
    #[must_use]
    pub fn is_strife(&self) -> bool {
        self.inner.game() == Some(crustywad::WadGame::Strife)
    }

    /// Source map representation detected during assembly.
    #[must_use]
    pub fn format(&self) -> MapFormat {
        match self.inner.format() {
            crustywad::map::MapFormat::Doom => MapFormat::Doom,
            crustywad::map::MapFormat::Hexen => MapFormat::Hexen,
            crustywad::map::MapFormat::Udmf => MapFormat::Udmf,
            crustywad::map::MapFormat::Doom64 => MapFormat::Doom64,
            _ => MapFormat::Unknown,
        }
    }

    /// Number of map vertices.
    #[must_use]
    pub fn vertex_count(&self) -> usize {
        self.inner.vertices().len()
    }

    /// Number of map lines.
    #[must_use]
    pub fn linedef_count(&self) -> usize {
        self.inner.linedefs().len()
    }

    /// Number of map sectors.
    #[must_use]
    pub fn sector_count(&self) -> usize {
        self.inner.sectors().len()
    }

    /// Number of map things, including player starts.
    #[must_use]
    pub fn thing_count(&self) -> usize {
        self.inner.things().len()
    }

    /// Iterates map vertices in index order.
    pub fn vertices(&self) -> impl ExactSizeIterator<Item = MapVertex> + '_ {
        self.inner
            .vertices()
            .iter()
            .map(|vertex| MapVertex { x: vertex.x, y: vertex.y })
    }

    /// Iterates map lines in index order.
    pub fn linedefs(&self) -> impl ExactSizeIterator<Item = MapLinedef> + '_ {
        let classic = self.format() == MapFormat::Doom;
        // TODO: Expose all five Hexen/UDMF action arguments and activation
        // metadata when those action dialects are implemented. The parser
        // graph and original lumps remain retained for that conversion.
        self.inner.linedefs().iter().map(move |line| MapLinedef {
            start: line.start.0,
            end: line.end.0,
            front: line.right.map(|side| side.0),
            back: line.left.map(|side| side.0),
            flags: line.flags,
            special: line.special.special,
            tag: source_tag(line.special.args[0], classic),
        })
    }

    /// Iterates map sides in index order.
    pub fn sidedefs(&self) -> impl ExactSizeIterator<Item = MapSidedef> + '_ {
        self.inner.sidedefs().iter().map(|side| MapSidedef {
            sector: side.sector.0,
            x_offset: side.x_offset,
            y_offset: side.y_offset,
            upper: classic_texture_name(&side.upper),
            lower: classic_texture_name(&side.lower),
            middle: classic_texture_name(&side.middle),
        })
    }

    /// Iterates sectors in index order.
    pub fn sectors(&self) -> impl ExactSizeIterator<Item = MapSector> + '_ {
        let classic = self.format() == MapFormat::Doom;
        // TODO: Expose Doom 64 sector colors and raw behavior flags when its
        // lighting and sector-special features are implemented.
        self.inner.sectors().iter().map(move |sector| MapSector {
            floor_height: sector.floor_height,
            ceiling_height: sector.ceiling_height,
            floor_flat: classic_texture_name(&sector.floor_flat),
            ceiling_flat: classic_texture_name(&sector.ceiling_flat),
            light_level: sector.light,
            special: sector.special,
            tag: source_tag(sector.tag, classic),
        })
    }

    /// Iterates BSP segs in index order.
    pub fn segs(&self) -> impl ExactSizeIterator<Item = MapSeg> + '_ {
        self.bsp.segs.iter().copied()
    }

    /// Iterates BSP subsector ranges in index order.
    pub fn subsectors(
        &self,
    ) -> impl ExactSizeIterator<Item = MapSubsector> + '_ {
        self.bsp.subsectors.iter().cloned()
    }

    /// Iterates classic BSP nodes in index order; the root is last.
    pub fn nodes(&self) -> impl ExactSizeIterator<Item = MapNode> + '_ {
        self.bsp.nodes.iter().copied()
    }

    /// Iterates placed things in index order.
    pub fn things(&self) -> impl ExactSizeIterator<Item = MapThing> + '_ {
        // TODO: Expose Hexen/UDMF thing IDs and activation specials/arguments
        // when scripted and event-driven actors are implemented.
        self.inner.things().iter().map(|thing| MapThing {
            x: thing.x,
            y: thing.y,
            height: thing.height,
            angle: thing.angle,
            type_id: thing.type_id,
            flags: thing.flags,
        })
    }
}

/// Resolves the base sector represented by an ordered seg run and whether
/// later resolvable segs disagree with it.
///
/// The first seg whose linedef, direction-selected side, and sidedef resolve
/// supplies the base sector. Minisegs and segs without a usable side are
/// skipped. The input order is significant and must be the seg order from the
/// owning [`MapSubsector`]. Returns `None` when no seg resolves.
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

fn map_node_child(child: crustywad::map::NodeChild) -> MapNodeChild {
    match child {
        crustywad::map::NodeChild::Node(index) => MapNodeChild::Node(index.0),
        crustywad::map::NodeChild::Subsector(index) => {
            MapNodeChild::Subsector(index.0)
        }
    }
}

/// Reads a tag so that a line and a sector storing the same bits agree.
///
/// Classic engines compare the raw 16-bit tag fields. The parser widens a
/// classic line tag as unsigned but a sector tag as signed, so values above
/// `i16::MAX` would otherwise never match; both become `0..=65535` here.
/// Other formats keep the parser's value.
fn source_tag(tag: i32, classic: bool) -> i32 {
    if classic { tag.rem_euclid(0x1_0000) } else { tag }
}

fn classic_texture_name(reference: &TextureRef) -> Option<LumpName> {
    reference
        .as_name()
        .filter(|name| !name.is_empty() && *name != "-")
        .and_then(|name| LumpName::parse(name).ok())
}

impl DecodedMap {
    pub(crate) fn from_source(
        inner: Map,
        source_lumps: Vec<RawMapLump>,
    ) -> Self {
        let bsp = bsp::ClassicBsp::new(&inner);
        Self { inner, bsp, source_lumps }
    }
}
