//! Renderer-neutral access to strictly assembled Doom maps.

use crustywad::map::{Map, TextureRef};

use redlink_definitions::{
    LumpName, MapData, MapFormat, MapLinedef, MapNode, MapNodeChild, MapSector,
    MapSeg, MapSidedef, MapSubsector, MapThing, MapVertex,
};

mod bsp;
mod decode;

pub use decode::LoadedMap;

/// A validated, assembled map graph independent of GPU state and gameplay.
///
/// The parser representation remains private so Redlink can expose consumers
/// incrementally without making a third-party graph part of its public API.
///
/// Records refer to each other by their position in these iterators:
///
/// ```no_run
/// use redlink_resources::{LumpName, MapFormat, ResourceStore};
///
/// let (store, _) = ResourceStore::mount_iwad("DOOM1.WAD")?;
/// let id = store.find_map(LumpName::parse("E1M1")?).ok_or("no map")?;
/// let map = store.decode_map(id)?;
/// assert_eq!((map.name(), map.format()), ("E1M1", MapFormat::Doom));
/// assert_eq!(map.namespace(), None); // Only UDMF maps declare one.
/// assert!(!map.is_strife());
///
/// let sides: Vec<_> = map.sidedefs().collect();
/// for line in map.linedefs() {
///     let front = line.front.and_then(|side| sides.get(side)).ok_or("side")?;
///     assert!(front.sector < map.sector_count());
///     assert!(line.start < map.vertex_count());
/// }
/// // The classic node tree: segs in subsectors in nodes, the root last.
/// let counts = (map.segs().len(), map.subsectors().len(), map.nodes().len());
/// println!("{counts:?}");
///
/// // The same records as plain vectors, as `redlink-engine` takes them.
/// let data = map.map_data();
/// assert_eq!(data.vertices.len(), map.vertices().len());
/// assert_eq!(data.sectors.len(), map.sectors().len());
/// assert_eq!(data.things.len(), map.things().len());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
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
    /// See the [example](crate::ResourceStore::load_map).
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Original bytes, before format-specific record normalization.
    /// See the [example](crate::ResourceStore::load_map).
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

impl DecodedMap {
    /// Original bytes of the map marker and its complete data-lump group.
    ///
    /// These bytes remain available alongside normalized records so future
    /// format features can recover fields a current parser projection does not
    /// yet expose. See the [example](crate::ResourceStore::load_map).
    pub fn source_lumps(&self) -> impl ExactSizeIterator<Item = &RawMapLump> {
        self.source_lumps.iter()
    }

    /// UDMF namespace declared by this map, when it uses UDMF encoding.
    /// See the [example](Self).
    #[must_use]
    pub fn namespace(&self) -> Option<&str> {
        self.inner.namespace()
    }

    /// Map marker name, such as `E1M1` or `MAP01`. See the [example](Self).
    #[must_use]
    pub fn name(&self) -> &str {
        self.inner.name()
    }

    /// Whether the parser identified Strife data, whose maps share the classic
    /// Doom layout but not its special numbering. See the [example](Self).
    #[must_use]
    pub fn is_strife(&self) -> bool {
        self.inner.game() == Some(crustywad::WadGame::Strife)
    }

    /// Source map representation detected during assembly.
    /// See the [example](Self).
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

    /// Number of map vertices. See the [example](Self).
    #[must_use]
    pub fn vertex_count(&self) -> usize {
        self.inner.vertices().len()
    }

    /// Number of map lines. See the [example](crate::ResourceStore::load_map).
    #[must_use]
    pub fn linedef_count(&self) -> usize {
        self.inner.linedefs().len()
    }

    /// Number of map sectors. See the [example](Self).
    #[must_use]
    pub fn sector_count(&self) -> usize {
        self.inner.sectors().len()
    }

    /// Number of map things, including player starts.
    /// See the [example](crate::ResourceStore::load_map).
    #[must_use]
    pub fn thing_count(&self) -> usize {
        self.inner.things().len()
    }

    /// Iterates map vertices in index order. See the [example](Self).
    pub fn vertices(&self) -> impl ExactSizeIterator<Item = MapVertex> + '_ {
        self.inner
            .vertices()
            .iter()
            .map(|vertex| MapVertex { x: vertex.x, y: vertex.y })
    }

    /// Iterates map lines in index order.
    ///
    /// For Hexen and UDMF, `tag` contains the first action argument. Consult
    /// [`Self::source_lumps`] for other action arguments and original flags.
    /// See the [example](Self).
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

    /// Iterates map sides in index order. See the [example](Self).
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

    /// Iterates sectors in index order. See the [example](Self).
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

    /// Iterates BSP segs in index order. See the [example](Self).
    pub fn segs(&self) -> impl ExactSizeIterator<Item = MapSeg> + '_ {
        self.bsp.segs.iter().copied()
    }

    /// Iterates BSP subsector ranges in index order. See the [example](Self).
    pub fn subsectors(
        &self,
    ) -> impl ExactSizeIterator<Item = MapSubsector> + '_ {
        self.bsp.subsectors.iter().cloned()
    }

    /// Iterates classic BSP nodes in index order; the root is last.
    /// See the [example](Self).
    pub fn nodes(&self) -> impl ExactSizeIterator<Item = MapNode> + '_ {
        self.bsp.nodes.iter().copied()
    }

    /// Iterates placed things in index order.
    ///
    /// [`MapThing`] omits Hexen and UDMF thing IDs, activation specials and
    /// their arguments. The original data remains in [`Self::source_lumps`].
    /// See the [example](Self).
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
    /// The map as plain records, listed in the order of the iterators above.
    /// See the [example](Self).
    #[must_use]
    pub fn map_data(&self) -> MapData {
        let lump = |name: &str| {
            self.source_lumps()
                .find(|lump| lump.name() == name)
                .map(RawMapLump::bytes)
        };
        MapData {
            name: self.name().to_owned(),
            format: self.format(),
            strife: self.is_strife(),
            vertices: self.vertices().collect(),
            linedefs: self.linedefs().collect(),
            sidedefs: self.sidedefs().collect(),
            sectors: self.sectors().collect(),
            segs: self.segs().collect(),
            subsectors: self.subsectors().collect(),
            nodes: self.nodes().collect(),
            things: self.things().collect(),
            reject: lump("REJECT").map(<[u8]>::to_vec).unwrap_or_default(),
            blockmap_origin: lump("BLOCKMAP")
                .and_then(<[u8]>::first_chunk::<4>)
                .map(|&[x_low, x_high, y_low, y_high]| {
                    (
                        i16::from_le_bytes([x_low, x_high]),
                        i16::from_le_bytes([y_low, y_high]),
                    )
                }),
        }
    }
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
