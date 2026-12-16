//! Building a runtime level from a decoded map.

use std::sync::Arc;

use redlink_definitions::actors::boss_death_specials;
use redlink_resources::{
    DecodedMap, MapFormat, MapSidedef, WallTextureCatalog,
    resolve_base_subsector_sector,
};

use super::blockmap::{block_extent, blockmap_origin};
use super::bsp::{point_subsector, runtime_node, validate_bsp};
use super::parts::{LevelParts, RuntimeSubsectors};
use super::{
    MapPoint, RuntimeLevel, RuntimeLine, RuntimeMapError, RuntimeNode,
    RuntimeSector, RuntimeSectorId, RuntimeThing, RuntimeThingId,
};
use crate::compat::{CompatibilityProfile, GameFamily};
use crate::specials::{decode_line_special, decode_sector_special};

impl RuntimeLevel {
    /// Converts resource-owned decoded map records into gameplay state,
    /// interpreting specials under `profile`.
    pub fn from_decoded(
        source_map: Arc<DecodedMap>,
        profile: CompatibilityProfile,
        textures: &WallTextureCatalog,
    ) -> Result<Self, RuntimeMapError> {
        let map = source_map.as_ref();
        check_supported(map, profile)?;
        let sidedefs: Vec<_> = map.sidedefs().collect();
        let mut sectors = runtime_sectors(map, profile);
        let lines = runtime_lines(map, &sidedefs, sectors.len(), profile)?;
        set_lower_texture_heights(
            &mut sectors,
            &lines,
            map,
            &sidedefs,
            textures,
        );
        let subsectors = runtime_subsectors(map, &sidedefs)?;
        let nodes: Vec<_> = map.nodes().map(runtime_node).collect();
        validate_bsp(&nodes, subsectors.sectors.len())?;
        let things = runtime_things(map, &nodes, &subsectors.sectors)?;

        let blockmap_origin = blockmap_origin(map);
        let mut level = Self::new(LevelParts {
            lines,
            sectors,
            subsectors,
            nodes,
            things,
            blockmap_origin,
            blockmap_size: block_extent(blockmap_origin, map),
            profile,
        });
        level.reject = map
            .source_lumps()
            .find(|lump| lump.name() == "REJECT")
            .map(|lump| lump.bytes().to_vec())
            .unwrap_or_default();
        level.map30 = map.name().eq_ignore_ascii_case("MAP30");
        level.boss_deaths = boss_death_specials(map.name());
        level.map_format = Some(map.format());
        Ok(level)
    }
}

fn check_supported(
    map: &DecodedMap,
    profile: CompatibilityProfile,
) -> Result<(), RuntimeMapError> {
    let name = || map.name().to_owned();
    if map.format() != MapFormat::Doom {
        return Err(RuntimeMapError::UnsupportedMapFormat {
            map: name(),
            format: map.format(),
        });
    }
    if profile.game != GameFamily::Doom {
        return Err(RuntimeMapError::UnsupportedActionGame {
            map: name(),
            game: profile.game,
        });
    }
    if !profile.level.has_parameters() {
        return Err(RuntimeMapError::UnsupportedCompatibilityStandard {
            map: name(),
            standard: profile.level.standard(),
        });
    }
    Ok(())
}

fn runtime_sectors(
    map: &DecodedMap,
    profile: CompatibilityProfile,
) -> Vec<RuntimeSector> {
    map.sectors()
        .map(|sector| RuntimeSector {
            floor_height: f64::from(sector.floor_height),
            floor_flat: sector.floor_flat,
            lower_texture_height: None,
            ceiling_height: f64::from(sector.ceiling_height),
            ceiling_flat: sector.ceiling_flat,
            light_level: sector.light_level,
            special: decode_sector_special(
                sector.special,
                map.format(),
                profile,
            ),
            tag: sector.tag,
            sound_target: None,
        })
        .collect()
}

fn runtime_lines(
    map: &DecodedMap,
    sidedefs: &[MapSidedef],
    sector_count: usize,
    profile: CompatibilityProfile,
) -> Result<Vec<RuntimeLine>, RuntimeMapError> {
    let vertices: Vec<_> =
        map.vertices().map(|v| MapPoint { x: v.x, y: v.y }).collect();
    let vertex = |line, role, vertex| {
        vertices
            .get(vertex)
            .copied()
            .ok_or(RuntimeMapError::MissingLineVertex { line, role, vertex })
    };
    let mut lines = Vec::with_capacity(map.linedef_count());
    for (index, line) in map.linedefs().enumerate() {
        let start = vertex(index, "start", line.start)?;
        let end = vertex(index, "end", line.end)?;
        if start == end {
            return Err(RuntimeMapError::ZeroLengthLine { line: index });
        }
        let sector = |side, sidedef| {
            sector_for_side(index, side, sidedef, sidedefs, sector_count)
        };
        lines.push(RuntimeLine {
            start,
            end,
            front: sector("front", line.front)?,
            back: sector("back", line.back)?,
            flags: line.flags,
            special: decode_line_special(line.special, map.format(), profile),
            tag: line.tag,
            front_sidedef: line.front,
        });
    }
    Ok(lines)
}

fn sector_for_side(
    line: usize,
    side: &'static str,
    sidedef: Option<usize>,
    sidedefs: &[MapSidedef],
    sector_count: usize,
) -> Result<Option<RuntimeSectorId>, RuntimeMapError> {
    let Some(sidedef_index) = sidedef else { return Ok(None) };
    let sidedef =
        sidedefs.get(sidedef_index).ok_or(RuntimeMapError::MissingSidedef {
            line,
            side,
            sidedef: sidedef_index,
        })?;
    if sidedef.sector >= sector_count {
        return Err(RuntimeMapError::MissingSector {
            sidedef: sidedef_index,
            sector: sidedef.sector,
        });
    }
    Ok(Some(RuntimeSectorId(sidedef.sector)))
}

/// Notes the shortest lower texture around each sector, which a floor raised
/// by its lower texture moves up by. A side without one counts as the first
/// texture. Source: `raiseToTexture`.
fn set_lower_texture_heights(
    sectors: &mut [RuntimeSector],
    lines: &[RuntimeLine],
    map: &DecodedMap,
    sidedefs: &[MapSidedef],
    textures: &WallTextureCatalog,
) {
    for (line, linedef) in lines.iter().zip(map.linedefs()) {
        let (Some(front), Some(back)) = (line.front, line.back) else {
            continue;
        };
        if !line.has_two_sided_flag() {
            continue;
        }
        let shortest = [linedef.front, linedef.back]
            .into_iter()
            .flatten()
            .filter_map(|side| sidedefs.get(side))
            .filter_map(|side| match side.lower {
                Some(name) => textures.height(name),
                None => textures.first_height(),
            })
            .min();
        let Some(shortest) = shortest else { continue };
        for id in [front, back] {
            if let Some(sector) = sectors.get_mut(id.index()) {
                let height = &mut sector.lower_texture_height;
                *height =
                    Some(height.map_or(shortest, |known| known.min(shortest)));
            }
        }
    }
}

fn runtime_subsectors(
    map: &DecodedMap,
    sidedefs: &[MapSidedef],
) -> Result<RuntimeSubsectors, RuntimeMapError> {
    let linedefs: Vec<_> = map.linedefs().collect();
    let segs: Vec<_> = map.segs().collect();
    let mut subsectors = RuntimeSubsectors {
        seg_lines: segs.iter().map(|seg| seg.linedef).collect(),
        ..RuntimeSubsectors::default()
    };
    for (index, subsector) in map.subsectors().enumerate() {
        let first = subsector.first_seg;
        if subsector.seg_count == 0 {
            return Err(RuntimeMapError::EmptySubsector { subsector: index });
        }
        let missing_seg = |seg| RuntimeMapError::MissingSubsectorSeg {
            subsector: index,
            seg,
        };
        let end = first
            .checked_add(subsector.seg_count)
            .ok_or_else(|| missing_seg(first))?;
        let own_segs = segs
            .get(first..end)
            .ok_or_else(|| missing_seg(first.max(segs.len())))?;
        let (sector, _) =
            resolve_base_subsector_sector(own_segs, &linedefs, sidedefs)
                .ok_or(RuntimeMapError::MissingSubsectorSector {
                    subsector: index,
                    seg: first,
                })?;
        subsectors.sectors.push(RuntimeSectorId(sector));
        subsectors.segs.push(first..end);
    }
    Ok(subsectors)
}

fn runtime_things(
    map: &DecodedMap,
    nodes: &[RuntimeNode],
    subsector_sectors: &[RuntimeSectorId],
) -> Result<Vec<RuntimeThing>, RuntimeMapError> {
    let mut things = Vec::with_capacity(map.thing_count());
    for (index, thing) in map.things().enumerate() {
        let invalid = RuntimeMapError::InvalidThing { thing: index };
        let position = MapPoint { x: thing.x, y: thing.y };
        if ![thing.x, thing.y, thing.height].into_iter().all(f64::is_finite) {
            return Err(invalid);
        }
        let Some(&sector) =
            point_subsector(nodes, subsector_sectors.len(), position)
                .ok()
                .and_then(|subsector| subsector_sectors.get(subsector))
        else {
            return Err(invalid);
        };
        things.push(RuntimeThing {
            id: RuntimeThingId(index),
            position,
            height: thing.height,
            angle_degrees: thing.angle,
            type_id: thing.type_id,
            flags: thing.flags,
            sector,
        });
    }
    Ok(things)
}
