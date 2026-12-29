//! Building a runtime level from map data.

use redlink_definitions::actors::boss_death_specials;
use redlink_definitions::{
    GameDefinitions, LumpName, MapData, MapFormat, MapSidedef,
    resolve_base_subsector_sector, switch_pair,
};
use std::collections::BTreeSet;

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
    /// Builds the level from `map`, interpreting specials under `profile`
    /// and playing with `definitions`.
    /// `texture_height` gives a wall texture's height by name; no name means
    /// the first texture, the original's texture 0. `switch_pairs` are the
    /// switch textures; list only pairs whose two textures exist, since a press
    /// clicks on every line that shows one.
    /// See the [example](crate::LevelOptions).
    ///
    /// # Errors
    ///
    /// Returns [`RuntimeMapError`] for a map or profile the engine does not
    /// support, and for the first record that refers to a missing one.
    pub fn from_map_data(
        map: &MapData,
        profile: CompatibilityProfile,
        definitions: &'static GameDefinitions,
        texture_height: &dyn Fn(Option<LumpName>) -> Option<u16>,
        switch_pairs: &[[LumpName; 2]],
    ) -> Result<Self, RuntimeMapError> {
        check_supported(map, profile)?;
        let sidedefs = &map.sidedefs;
        let mut sectors = runtime_sectors(map, profile);
        let lines = runtime_lines(map, sidedefs, sectors.len(), profile)?;
        set_step_texture_heights(
            &mut sectors,
            &lines,
            map,
            sidedefs,
            texture_height,
            profile,
        );
        let subsectors = runtime_subsectors(map, sidedefs)?;
        let nodes: Vec<_> =
            map.nodes.iter().copied().map(runtime_node).collect();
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
            definitions,
        });
        level.reject.clone_from(&map.reject);
        level.map30 = map.name.eq_ignore_ascii_case("MAP30");
        level.map_format = Some(map.format);
        let entry = definitions.map_entry(&map.name);
        match entry.and_then(|entry| entry.boss_actions.as_ref()) {
            Some(actions) => level.set_boss_actions(&map.name, actions),
            None => level.boss_deaths = boss_death_specials(&map.name),
        }
        level.switch_lines = switch_lines(map, switch_pairs);
        Ok(level)
    }
}

fn check_supported(
    map: &MapData,
    profile: CompatibilityProfile,
) -> Result<(), RuntimeMapError> {
    let name = || map.name.clone();
    if map.format != MapFormat::Doom {
        return Err(RuntimeMapError::UnsupportedMapFormat {
            map: name(),
            format: map.format,
        });
    }
    if profile.game != GameFamily::Doom {
        return Err(RuntimeMapError::UnsupportedActionGame {
            map: name(),
            game: profile.game,
        });
    }
    if let Some(standard) = profile.unsupported_standard() {
        return Err(RuntimeMapError::UnsupportedCompatibilityStandard {
            map: name(),
            standard,
        });
    }
    Ok(())
}

fn runtime_sectors(
    map: &MapData,
    profile: CompatibilityProfile,
) -> Vec<RuntimeSector> {
    map.sectors
        .iter()
        .map(|sector| RuntimeSector {
            floor_height: f64::from(sector.floor_height),
            floor_flat: sector.floor_flat,
            lower_texture_height: None,
            upper_texture_height: None,
            ceiling_height: f64::from(sector.ceiling_height),
            ceiling_flat: sector.ceiling_flat,
            light_level: sector.light_level,
            special: decode_sector_special(sector.special, map.format, profile),
            tag: sector.tag,
            sound_target: None,
        })
        .collect()
}

fn runtime_lines(
    map: &MapData,
    sidedefs: &[MapSidedef],
    sector_count: usize,
    profile: CompatibilityProfile,
) -> Result<Vec<RuntimeLine>, RuntimeMapError> {
    let vertices: Vec<_> =
        map.vertices.iter().map(|v| MapPoint { x: v.x, y: v.y }).collect();
    let vertex = |line, role, vertex| {
        vertices
            .get(vertex)
            .copied()
            .ok_or(RuntimeMapError::MissingLineVertex { line, role, vertex })
    };
    let mut lines = Vec::with_capacity(map.linedefs.len());
    for (index, line) in map.linedefs.iter().enumerate() {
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
            flags: profile.line_flags(line.flags),
            special: decode_line_special(line.special, map.format, profile),
            tag: line.tag,
            front_sidedef: line.front,
            front_offsets: line
                .front
                .and_then(|side| sidedefs.get(side))
                .map_or([0; 2], |side| [side.x_offset, side.y_offset]),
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

/// The shortest texture around a sector that has none, in map units.
// QUIRK: Boom starts its search here, so the plane goes as far as it can.
const NO_SHORTEST_TEXTURE: u16 = 32_000;

/// Notes the shortest lower and upper texture around each sector, which a
/// floor or ceiling can move by. A side without one counts as the first
/// texture in the original and not at all in Boom. Source: `raiseToTexture`,
/// and Boom's `P_FindShortestTextureAround` and `P_FindShortestUpperAround`.
fn set_step_texture_heights(
    sectors: &mut [RuntimeSector],
    lines: &[RuntimeLine],
    map: &MapData,
    sidedefs: &[MapSidedef],
    texture_height: &dyn Fn(Option<LumpName>) -> Option<u16>,
    profile: CompatibilityProfile,
) {
    let ignores_missing = profile.ignores_missing_textures();
    if ignores_missing {
        for sector in sectors.iter_mut() {
            sector.lower_texture_height = Some(NO_SHORTEST_TEXTURE);
            sector.upper_texture_height = Some(NO_SHORTEST_TEXTURE);
        }
    }
    for (line, linedef) in lines.iter().zip(&map.linedefs) {
        let (Some(front), Some(back)) = (line.front, line.back) else {
            continue;
        };
        if !line.has_two_sided_flag() {
            continue;
        }
        let shortest = |texture: fn(&MapSidedef) -> Option<LumpName>| {
            [linedef.front, linedef.back]
                .into_iter()
                .flatten()
                .filter_map(|side| sidedefs.get(side))
                .map(texture)
                .filter(|name| name.is_some() || !ignores_missing)
                .filter_map(texture_height)
                .min()
        };
        let lower = shortest(|side| side.lower);
        let upper = shortest(|side| side.upper);
        for id in [front, back] {
            if let Some(sector) = sectors.get_mut(id.index()) {
                lower_to(&mut sector.lower_texture_height, lower);
                lower_to(&mut sector.upper_texture_height, upper);
            }
        }
    }
}

fn lower_to(known: &mut Option<u16>, height: Option<u16>) {
    *known = known.iter().copied().chain(height).min();
}

/// The lines whose front side shows a switch texture. Source:
/// `P_ChangeSwitchTexture`.
fn switch_lines(
    map: &MapData,
    switch_pairs: &[[LumpName; 2]],
) -> BTreeSet<usize> {
    let shows_switch = |side: &MapSidedef| {
        [side.upper, side.middle, side.lower]
            .into_iter()
            .flatten()
            .any(|name| switch_pair(name, switch_pairs).is_some())
    };
    map.linedefs
        .iter()
        .enumerate()
        .filter(|(_, line)| {
            line.front
                .and_then(|side| map.sidedefs.get(side))
                .is_some_and(shows_switch)
        })
        .map(|(index, _)| index)
        .collect()
}

fn runtime_subsectors(
    map: &MapData,
    sidedefs: &[MapSidedef],
) -> Result<RuntimeSubsectors, RuntimeMapError> {
    let linedefs = &map.linedefs;
    let segs = &map.segs;
    let mut subsectors = RuntimeSubsectors {
        seg_lines: segs.iter().map(|seg| seg.linedef).collect(),
        ..RuntimeSubsectors::default()
    };
    for (index, subsector) in map.subsectors.iter().enumerate() {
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
        let (sector, _) = resolve_base_subsector_sector(
            own_segs, linedefs, sidedefs,
        )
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
    map: &MapData,
    nodes: &[RuntimeNode],
    subsector_sectors: &[RuntimeSectorId],
) -> Result<Vec<RuntimeThing>, RuntimeMapError> {
    let mut things = Vec::with_capacity(map.things.len());
    for (index, thing) in map.things.iter().enumerate() {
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
