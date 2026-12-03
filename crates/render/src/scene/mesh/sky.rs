//! The sky: its texture, and the groups of sky sectors drawn at one height.

use redlink_resources::{LumpName, MapSector, WallTextureCatalog};

/// Flat that marks a plane as open sky.
pub(super) const SKY_FLAT: &str = "F_SKY1";

/// The sky flat and the wall texture drawn in its place.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Sky<'a> {
    pub(super) flat: LumpName,
    pub(super) texture: LumpName,
    /// For every sector with a sky ceiling, the sector with the highest
    /// ceiling among the sky sectors it is connected to; see
    /// [`sky_group_tops`].
    pub(super) tops: &'a [Option<usize>],
}

impl<'a> Sky<'a> {
    /// Resolves the sky for a map, or `None` when its texture is absent;
    /// sky planes are then omitted.
    pub(super) fn for_map(
        map_name: &str,
        textures: &WallTextureCatalog,
        tops: &'a [Option<usize>],
    ) -> Option<Self> {
        let texture = classic_sky_texture(map_name)?;
        textures.get(texture)?;
        Some(Self { flat: LumpName::parse(SKY_FLAT).ok()?, texture, tops })
    }

    /// Highest sky sector connected to `sector`, when it has a sky ceiling.
    pub(super) fn top(&self, sector: usize) -> Option<usize> {
        self.tops.get(sector).copied().flatten()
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
