//! The sky: its texture, and the groups of sky sectors drawn at one height.

use std::collections::{BTreeMap, VecDeque, btree_map::Entry};

use redlink_resources::{LumpName, MapSector, MapSidedef, WallTextureCatalog};

use super::{
    SceneMaterial, SceneMaterialKind, ScenePlane, ScrollingSurface,
    SkyTransfer, TextureScroll,
};

/// Flat that marks a plane as open sky.
pub(super) const SKY_FLAT: &str = "F_SKY1";

/// The sky flat and the wall texture drawn in its place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Sky<'a> {
    pub(super) flat: LumpName,
    pub(super) texture: LumpName,
    /// For every sector with a sky ceiling, the sector with the highest
    /// ceiling among the sky sectors it is connected to; see
    /// [`sky_group_tops`].
    pub(super) tops: &'a [Option<usize>],
    /// The skies of the sectors that have one of their own.
    pub(super) own: &'a BTreeMap<usize, OwnSky>,
    /// The planes whose flat shows a sky of its own.
    pub(super) mapped: &'a MappedSkies,
}

/// The planes and flats that ID24's `SKYDEFS` makes a sky other than the
/// map's.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct MappedSkies {
    pub(super) planes: BTreeMap<ScenePlane, OwnSky>,
    /// The material of each such flat of the map.
    pub(super) flats: BTreeMap<LumpName, SceneMaterial>,
}

impl MappedSkies {
    /// Finds the planes with one of `flats`, which come with the texture of
    /// their sky, and gives them [`SKY_FLAT`] instead, so that all rules for
    /// the sky hold for them. A flat whose texture nothing defines stays.
    pub(super) fn take_from(
        sectors: &mut [MapSector],
        flats: &BTreeMap<LumpName, LumpName>,
        textures: &WallTextureCatalog,
    ) -> Self {
        let mut mapped = Self::default();
        let Ok(sky_flat) = LumpName::parse(SKY_FLAT) else { return mapped };
        for (index, sector) in sectors.iter_mut().enumerate() {
            for (plane, flat) in [
                (ScenePlane::floor(index), &mut sector.floor_flat),
                (ScenePlane::ceiling(index), &mut sector.ceiling_flat),
            ] {
                let Some(name) = *flat else { continue };
                let Some(&texture) = flats
                    .get(&name)
                    .filter(|&&texture| textures.get(texture).is_some())
                else {
                    continue;
                };
                let kind = SceneMaterialKind::Sky;
                let material = SceneMaterial { name: texture, kind };
                let scroll = TextureScroll::default();
                let sky = OwnSky { material, offsets: [0.0; 2], scroll };
                mapped.planes.insert(plane, sky);
                mapped.flats.insert(name, material);
                *flat = Some(sky_flat);
            }
        }
        mapped
    }
}

/// The sky of one sector or plane that is not the map's. Sources: MBF's lines
/// 271 and 272, as `R_DrawPlanes` draws them, which take it from a sidedef,
/// and [`MappedSkies`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct OwnSky {
    pub(super) material: SceneMaterial,
    /// The offsets of the sidedef, which the sky's vertices carry in place of
    /// texture coordinates.
    pub(super) offsets: [f32; 2],
    /// The scrolling of the sidedef.
    pub(super) scroll: TextureScroll,
}

/// The sky each sector in `transfers` gets. A sidedef without an upper texture
/// gives none, so the map's stays.
pub(super) fn own_skies(
    transfers: &BTreeMap<usize, SkyTransfer>,
    sidedefs: &[MapSidedef],
    textures: &WallTextureCatalog,
    scroll_entries: &BTreeMap<ScrollingSurface, u32>,
) -> BTreeMap<usize, OwnSky> {
    let own = |transfer: &SkyTransfer| {
        let side = sidedefs.get(transfer.sidedef)?;
        let name = side.upper?;
        let mirrored = transfer.mirrored;
        let kind = SceneMaterialKind::TransferredSky { mirrored };
        let entry = ScrollingSurface::Side(transfer.sidedef);
        Some(OwnSky {
            material: SceneMaterial { name, kind },
            offsets: [side.x_offset as f32, side.y_offset as f32],
            scroll: TextureScroll {
                entry: scroll_entries.get(&entry).copied(),
                texture_width: textures.get(name)?.width,
            },
        })
    };
    transfers
        .iter()
        .filter_map(|(&sector, transfer)| Some((sector, own(transfer)?)))
        .collect()
}

/// Gives the sky sectors without a sky of their own that of the nearest sector
/// connected to them, if its texture is that of the map's sky, `map_sky`.
///
/// Line 271 shows a texture mirrored from how the map's sky shows it, and with
/// the offsets of a sidedef. A map that transfers its own sky to most sectors
/// but not to all would show seams between the two, as it does in MBF.
/// `tops` are those of [`sky_group_tops`], and `links` are the sector pairs of
/// two-sided lines.
pub(super) fn spread_map_sky(
    own: &mut BTreeMap<usize, OwnSky>,
    map_sky: LumpName,
    tops: &[Option<usize>],
    links: &[(usize, usize)],
) {
    let is_sky = |sector: usize| tops.get(sector).is_some_and(Option::is_some);
    let mut spreading: VecDeque<_> = own
        .iter()
        .filter(|&(&sector, sky)| {
            is_sky(sector) && sky.material.name == map_sky
        })
        .map(|(&sector, &sky)| (sector, sky))
        .collect();
    if spreading.is_empty() {
        return;
    }
    let mut neighbours: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for &(first, second) in links {
        if is_sky(first) && is_sky(second) {
            neighbours.entry(first).or_default().push(second);
            neighbours.entry(second).or_default().push(first);
        }
    }
    while let Some((sector, sky)) = spreading.pop_front() {
        for &neighbour in neighbours.get(&sector).into_iter().flatten() {
            if let Entry::Vacant(bare) = own.entry(neighbour) {
                bare.insert(sky);
                spreading.push_back((neighbour, sky));
            }
        }
    }
}

impl<'a> Sky<'a> {
    /// Highest sky sector connected to `sector`, when it has a sky ceiling.
    pub(super) fn top(&self, sector: usize) -> Option<usize> {
        self.tops.get(sector).copied().flatten()
    }

    /// The sky that a line gives `sector` instead of the map's.
    pub(super) fn transferred(&self, sector: usize) -> Option<&'a OwnSky> {
        self.own.get(&sector)
    }

    /// The sky that `plane` shows instead of the map's.
    pub(super) fn own(&self, plane: ScenePlane) -> Option<&'a OwnSky> {
        let mapped = self.mapped.planes.get(&plane);
        mapped.or_else(|| self.transferred(plane.sector))
    }
}

/// For every sector with a sky ceiling, finds the sector with the highest
/// ceiling among the sky sectors reachable from it across two-sided lines.
///
/// Classic Doom leaves the gap above a line between two sky ceilings to the
/// sky, so a lower sky ceiling never hides what is seen through such a
/// line. Drawing every sky ceiling of a connected group at the group's
/// highest ceiling reproduces that with depth-tested geometry. `links` are
/// the sector pairs of two-sided lines.
pub(super) fn sky_group_tops(
    sectors: &[MapSector],
    links: impl Iterator<Item = (usize, usize)>,
) -> Vec<Option<usize>> {
    let sky_flat = LumpName::parse(SKY_FLAT).ok();
    let is_sky = |index: usize| {
        sectors.get(index).is_some_and(|sector| {
            sky_flat.is_some() && sector.ceiling_flat == sky_flat
        })
    };
    // Union-find over sectors; a root is the highest sector of its group.
    let mut parent: Vec<usize> = (0..sectors.len()).collect();
    let find = |parent: &mut Vec<usize>, mut index: usize| {
        while let Some(&next) = parent.get(index)
            && next != index
        {
            // Halve the path so later lookups are short.
            let grandparent = parent.get(next).copied().unwrap_or(next);
            if let Some(slot) = parent.get_mut(index) {
                *slot = grandparent;
            }
            index = grandparent;
        }
        index
    };
    let height = |index: usize| {
        sectors.get(index).map_or(i32::MIN, |sector| sector.ceiling_height)
    };
    for (first, second) in links {
        if !is_sky(first) || !is_sky(second) {
            continue;
        }
        let (first, second) =
            (find(&mut parent, first), find(&mut parent, second));
        if first == second {
            continue;
        }
        // Ties keep the lower index as the root, for a stable result.
        let (root, child) = if (height(second), std::cmp::Reverse(second))
            > (height(first), std::cmp::Reverse(first))
        {
            (second, first)
        } else {
            (first, second)
        };
        if let Some(slot) = parent.get_mut(child) {
            *slot = root;
        }
    }
    (0..sectors.len())
        .map(|index| is_sky(index).then(|| find(&mut parent, index)))
        .collect()
}

/// The sky texture of a map: the `chosen` one if it is mounted, or else the one
/// its name selects. Without either, sky planes are omitted.
pub(super) fn sky_texture(
    map_name: &str,
    chosen: Option<LumpName>,
    textures: &WallTextureCatalog,
) -> Option<LumpName> {
    [chosen, classic_sky_texture(map_name)]
        .into_iter()
        .flatten()
        .find(|&name| textures.get(name).is_some())
}

/// Sky texture classic Doom selects from the map name: `SKY1`–`SKY4` by
/// episode for `ExMy`, and `SKY1`, `SKY2` or `SKY3` for `MAPxx` below 12,
/// below 21, and from 21. Other names use `SKY1`.
pub(super) fn classic_sky_texture(map_name: &str) -> Option<LumpName> {
    let name = match map_name.as_bytes() {
        [b'E', b'2', b'M', ..] => "SKY2",
        [b'E', b'3', b'M', ..] => "SKY3",
        [b'E', b'4', b'M', ..] => "SKY4",
        [b'M', b'A', b'P', tens @ b'0'..=b'9', ones @ b'0'..=b'9', ..] => {
            match (tens - b'0') * 10 + (ones - b'0') {
                0..12 => "SKY1",
                12..21 => "SKY2",
                _ => "SKY3",
            }
        }
        _ => "SKY1",
    };
    LumpName::parse(name).ok()
}
