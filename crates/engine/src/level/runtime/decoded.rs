use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use redlink_resources::{
    DecodedMap, WallTextureCatalog, resolve_base_subsector_sector,
};

use super::spatial::{
    build_line_grid, build_thing_grid, point_subsector, runtime_node,
    validate_bsp,
};
use super::{
    ActorArena, KeyPickup, MapPoint, PlayerStart, RuntimeLevel, RuntimeLine,
    RuntimeMapError, RuntimeSector, RuntimeSectorId, RuntimeThing,
    RuntimeThingId, SkillLevel, TWO_SIDED, TeleportDestination,
};
use crate::compat::CompatibilityProfile;
use crate::specials::{decode_line_special, decode_sector_special};

const TELEPORT_DESTINATION: u16 = 14;

impl RuntimeLevel {
    /// Converts resource-owned decoded map records into gameplay state,
    /// interpreting specials under `profile`.
    pub fn from_decoded(
        source_map: Arc<DecodedMap>,
        profile: CompatibilityProfile,
        textures: &WallTextureCatalog,
    ) -> Result<Self, RuntimeMapError> {
        let map = source_map.as_ref();
        let format = map.format();
        if format != redlink_resources::MapFormat::Doom {
            return Err(RuntimeMapError::UnsupportedMapFormat {
                map: map.name().to_owned(),
                format,
            });
        }
        if profile.game != crate::compat::GameFamily::Doom {
            return Err(RuntimeMapError::UnsupportedActionGame {
                map: map.name().to_owned(),
                game: profile.game,
            });
        }
        if !profile.level.has_parameters() {
            return Err(RuntimeMapError::UnsupportedCompatibilityStandard {
                map: map.name().to_owned(),
                standard: profile.level.standard(),
            });
        }
        let vertices: Vec<_> = map.vertices().collect();
        let blockmap_origin = super::blockmap::blockmap_origin(map);
        let map30 = map.name().eq_ignore_ascii_case("MAP30");
        let sidedefs: Vec<_> = map.sidedefs().collect();
        let map_lines: Vec<_> = map.linedefs().collect();
        let mut sectors: Vec<_> = map
            .sectors()
            .map(|sector| RuntimeSector {
                floor_height: f64::from(sector.floor_height),
                floor_flat: sector.floor_flat,
                lower_texture_height: None,
                ceiling_height: f64::from(sector.ceiling_height),
                light_level: sector.light_level,
                special: decode_sector_special(sector.special, format, profile),
                tag: sector.tag,
                sound_target: None,
            })
            .collect();
        let mut lines = Vec::with_capacity(map.linedef_count());
        for (line_index, line) in map_lines.iter().copied().enumerate() {
            let start = vertices.get(line.start).ok_or(
                RuntimeMapError::MissingLineVertex {
                    line: line_index,
                    role: "start",
                    vertex: line.start,
                },
            )?;
            let end = vertices.get(line.end).ok_or(
                RuntimeMapError::MissingLineVertex {
                    line: line_index,
                    role: "end",
                    vertex: line.end,
                },
            )?;
            if start.x == end.x && start.y == end.y {
                return Err(RuntimeMapError::ZeroLengthLine {
                    line: line_index,
                });
            }
            let front = sector_for_side(
                line_index,
                "front",
                line.front,
                &sidedefs,
                sectors.len(),
            )?;
            let back = sector_for_side(
                line_index,
                "back",
                line.back,
                &sidedefs,
                sectors.len(),
            )?;
            if line.flags & TWO_SIDED != 0
                && let (Some(front), Some(back)) = (front, back)
            {
                let height = [line.front, line.back]
                    .into_iter()
                    .flatten()
                    .filter_map(|side| sidedefs.get(side))
                    .filter_map(|side| match side.lower {
                        Some(name) => textures.height(name),
                        None => textures.first_height(),
                    })
                    .min();
                if let Some(height) = height {
                    for id in [front, back] {
                        if let Some(sector) = sectors.get_mut(id.index()) {
                            sector.lower_texture_height = Some(
                                sector
                                    .lower_texture_height
                                    .map_or(height, |previous| {
                                        previous.min(height)
                                    }),
                            );
                        }
                    }
                }
            }
            lines.push(RuntimeLine {
                start: MapPoint { x: start.x, y: start.y },
                end: MapPoint { x: end.x, y: end.y },
                front,
                back,
                flags: line.flags,
                special: decode_line_special(line.special, format, profile),
                tag: line.tag,
            });
        }

        let segs: Vec<_> = map.segs().collect();
        let subsectors: Vec<_> = map.subsectors().collect();
        let mut subsector_sectors = Vec::with_capacity(subsectors.len());
        let mut subsector_segs = Vec::with_capacity(subsectors.len());
        for (subsector_index, subsector) in subsectors.iter().enumerate() {
            if subsector.seg_count == 0 {
                return Err(RuntimeMapError::EmptySubsector {
                    subsector: subsector_index,
                });
            }
            let end = subsector
                .first_seg
                .checked_add(subsector.seg_count)
                .ok_or(RuntimeMapError::MissingSubsectorSeg {
                    subsector: subsector_index,
                    seg: subsector.first_seg,
                })?;
            let Some(run) = segs.get(subsector.first_seg..end) else {
                let seg = if subsector.first_seg < segs.len() {
                    segs.len()
                } else {
                    subsector.first_seg
                };
                return Err(RuntimeMapError::MissingSubsectorSeg {
                    subsector: subsector_index,
                    seg,
                });
            };
            let sector =
                resolve_base_subsector_sector(run, &map_lines, &sidedefs)
                    .map(|(sector, _)| RuntimeSectorId(sector))
                    .ok_or(RuntimeMapError::MissingSubsectorSector {
                        subsector: subsector_index,
                        seg: subsector.first_seg,
                    })?;
            subsector_sectors.push(sector);
            subsector_segs.push(subsector.first_seg..end);
        }
        let seg_lines = segs.iter().map(|seg| seg.linedef).collect();

        let nodes: Vec<_> = map.nodes().map(runtime_node).collect();
        validate_bsp(&nodes, subsector_sectors.len())?;
        let mut things = Vec::with_capacity(map.thing_count());
        let mut player_starts = [None; 4];
        for (index, thing) in map.things().enumerate() {
            let position = MapPoint { x: thing.x, y: thing.y };
            if !thing.x.is_finite()
                || !thing.y.is_finite()
                || !thing.height.is_finite()
            {
                return Err(RuntimeMapError::InvalidThing { thing: index });
            }
            let subsector =
                point_subsector(&nodes, subsector_sectors.len(), position)
                    .map_err(|_| RuntimeMapError::InvalidThing {
                        thing: index,
                    })?;
            let sector = *subsector_sectors
                .get(subsector)
                .ok_or(RuntimeMapError::InvalidThing { thing: index })?;
            let runtime_thing = RuntimeThing {
                id: RuntimeThingId(index),
                position,
                height: thing.height,
                angle_degrees: thing.angle,
                type_id: thing.type_id,
                flags: thing.flags,
                sector,
            };
            if let Some(player) =
                super::DoomPlayerNumber::from_thing_type(runtime_thing.type_id)
                && let Some(start) = player_starts.get_mut(player.index())
            {
                *start = Some(PlayerStart {
                    position: runtime_thing.position,
                    height: runtime_thing.height,
                    angle_degrees: runtime_thing.angle_degrees,
                    sector: runtime_thing.sector,
                });
            }
            things.push(runtime_thing);
        }
        let mut teleport_destinations = BTreeMap::<_, Vec<_>>::new();
        let mut keys = Vec::new();
        if format == redlink_resources::MapFormat::Doom {
            for thing in &things {
                let key = KeyPickup::kind(thing.type_id);
                if key.is_none() && thing.type_id != TELEPORT_DESTINATION {
                    continue;
                }
                if let Some((color, item)) = key {
                    keys.push(KeyPickup {
                        id: thing.id,
                        position: thing.position,
                        sector: thing.sector,
                        color,
                        item,
                    });
                } else {
                    teleport_destinations
                        .entry(thing.sector)
                        .or_default()
                        .push(TeleportDestination {
                            id: thing.id,
                            position: thing.position,
                            angle_degrees: thing.angle_degrees,
                        });
                }
            }
        }

        let (line_grid, overflow_lines) = build_line_grid(&lines);
        let (thing_grid, overflow_blocking_things) =
            build_thing_grid(&things, format);
        let reject = source_map
            .source_lumps()
            .find(|lump| lump.name() == "REJECT")
            .map(|lump| lump.bytes().to_vec())
            .unwrap_or_default();
        let boss_deaths =
            redlink_definitions::actors::boss_death_specials(map.name());
        Ok(Self {
            initial_lines: lines.clone(),
            lines,
            line_grid,
            overflow_lines,
            thing_grid,
            overflow_blocking_things,
            initial_sectors: sectors.clone(),
            sectors,
            subsector_sectors,
            seg_lines,
            subsector_segs,
            nodes,
            player_starts,
            things,
            actors: ActorArena::new(
                blockmap_origin,
                super::blockmap::block_extent(blockmap_origin, map),
            ),
            skill: SkillLevel::default(),
            monsters_enabled: true,
            fast: false,
            respawn: false,
            thing_collision_enabled: format
                == redlink_resources::MapFormat::Doom,
            collected_things: BTreeSet::new(),
            thing_pickup_revision: 0,
            source_map: Some(source_map),
            teleport_destinations,
            initial_keys: keys.clone(),
            keys,
            profile,
            random: crate::random::GameplayRandom::new_game(),
            reject,
            monster_line_uses: Vec::new(),
            monster_line_crossings: Vec::new(),
            player_hits: Vec::new(),
            shot_lines: Vec::new(),
            monster_shot_lines: Vec::new(),
            kills: 0,
            blockmap_origin,
            map30,
            found_secrets: 0,
            level_tics: 0,
            player_angle_degrees: 0.0,
            player_shadow: false,
            ghost_monsters: true,
            missing_weapons: &[],
            boss_deaths,
            boss_death_effects: Vec::new(),
            step_ids: Vec::new(),
            brain_targets: Vec::new(),
            brain_target_next: 0,
            brain_spit_toggle: false,
        })
    }
}

fn sector_for_side(
    line: usize,
    side: &'static str,
    sidedef: Option<usize>,
    sidedefs: &[redlink_resources::MapSidedef],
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
