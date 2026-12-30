//! Puts a level together from its parts, ready for a new game.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use redlink_definitions::actors::WeaponFlags;
use redlink_definitions::{GameDefinitions, GameMission};

use super::super::deep_water::water_controls;
use super::super::friction::sector_friction;
use super::super::light_transfer::borrowed_lights;
use super::super::sector_colormap::start_sector_colormaps;
use super::grid::{build_line_grid, build_thing_grid};
use super::moving::{MovingSectors, lift_tags};
use super::sector_index::SectorIndex;
use super::sides::Sides;
use super::spatial::sector_boxes;
use super::{
    ActorArena, BossBrain, Definitions, DoomPlayerNumber, KeyPickup, MapPoint,
    PlayerStart, RuntimeLevel, RuntimeLine, RuntimeNode, RuntimeSector,
    RuntimeSectorId, RuntimeThing, SkillLevel, TeleportDestination, TicEvents,
};
use crate::compat::CompatibilityProfile;
use crate::random::GameplayRandom;
use crate::things::key_kind;

const TELEPORT_DESTINATION: u16 = 14;

/// What differs between one level and the next.
pub(super) struct LevelParts {
    pub(super) lines: Vec<RuntimeLine>,
    pub(super) sectors: Vec<RuntimeSector>,
    pub(super) subsectors: RuntimeSubsectors,
    pub(super) nodes: Vec<RuntimeNode>,
    pub(super) things: Vec<RuntimeThing>,
    pub(super) blockmap_origin: MapPoint,
    /// Blocks along x and y.
    pub(super) blockmap_size: (i64, i64),
    pub(super) profile: CompatibilityProfile,
    pub(super) definitions: &'static GameDefinitions,
}

#[derive(Default)]
pub(super) struct RuntimeSubsectors {
    /// The sector of every subsector.
    pub(super) sectors: Vec<RuntimeSectorId>,
    /// The seg range of every subsector.
    pub(super) segs: Vec<Range<usize>>,
    /// The linedef of every seg; `None` for a seg without one.
    pub(super) seg_lines: Vec<Option<usize>>,
}

impl RuntimeLevel {
    pub(super) fn new(parts: LevelParts) -> Self {
        let LevelParts {
            lines,
            mut sectors,
            subsectors,
            nodes,
            things,
            blockmap_origin,
            blockmap_size,
            profile,
            definitions,
        } = parts;
        start_sector_colormaps(&lines, &mut sectors);
        let (line_grid, overflow_lines) = build_line_grid(&lines);
        let (thing_grid, overflow_blocking_things) =
            build_thing_grid(definitions, &things);
        let keys = key_pickups(definitions, &things);
        let sector_boxes = sector_boxes(&lines, sectors.len());
        let sector_index = SectorIndex::new(&lines, &sectors);
        let sector_friction = sector_friction(&lines, &sectors);
        let borrowed_lights = borrowed_lights(&lines, &sectors);
        let water_controls = water_controls(&lines, &sectors);
        let lift_tags = lift_tags(&lines);
        Self {
            sector_friction,
            borrowed_lights,
            water_controls,
            initial_lines: lines.clone(),
            lines,
            switch_lines: BTreeSet::new(),
            line_grid,
            overflow_lines,
            thing_grid,
            overflow_blocking_things,
            initial_sectors: sectors.clone(),
            sectors,
            sector_boxes,
            sector_index,
            subsector_sectors: subsectors.sectors,
            seg_lines: subsectors.seg_lines,
            subsector_segs: subsectors.segs,
            nodes,
            player_starts: player_starts(&things),
            teleport_destinations: teleport_destinations(&things),
            things,
            actors: ActorArena::new(blockmap_origin, blockmap_size),
            skill: SkillLevel::default(),
            monsters_enabled: true,
            fast: false,
            respawn: false,
            collected_things: BTreeSet::new(),
            loose_things: BTreeSet::new(),
            thing_pickup_revision: 0,
            map_format: None,
            initial_keys: keys.clone(),
            keys,
            profile,
            definitions: Definitions(definitions),
            random: GameplayRandom::new_game(),
            reject: Vec::new(),
            kills: 0,
            blockmap_origin,
            map30: false,
            found_secrets: 0,
            level_tics: 0,
            player_angle_degrees: 0.0,
            player_shadow: false,
            player_weapon: WeaponFlags::default(),
            ghost_monsters: true,
            missing_weapons: &[],
            mission: GameMission::Doom,
            missing_things: &[],
            boss_deaths: &[],
            boss_actions: Vec::new(),
            step_ids: Vec::new(),
            any_touchy: true,
            sides: Sides::default(),
            moving: MovingSectors::default(),
            lift_tags,
            events: TicEvents::default(),
            brain: BossBrain::default(),
        }
    }
}

/// Each player's start; the last one placed counts.
fn player_starts(things: &[RuntimeThing]) -> [Option<PlayerStart>; 4] {
    let mut starts = [None; 4];
    for thing in things {
        if let Some(player) = DoomPlayerNumber::from_thing_type(thing.type_id)
            && let Some(start) = starts.get_mut(player.index())
        {
            *start = Some(PlayerStart {
                position: thing.position,
                height: thing.height,
                angle_degrees: thing.angle_degrees,
                sector: thing.sector,
            });
        }
    }
    starts
}

fn key_pickups(
    game: &GameDefinitions,
    things: &[RuntimeThing],
) -> Vec<KeyPickup> {
    things
        .iter()
        .filter_map(|thing| {
            let (color, item) = key_kind(game, thing.type_id)?;
            Some(KeyPickup {
                id: thing.id,
                position: thing.position,
                sector: thing.sector,
                color,
                item,
            })
        })
        .collect()
}

fn teleport_destinations(
    things: &[RuntimeThing],
) -> BTreeMap<RuntimeSectorId, Vec<TeleportDestination>> {
    let mut destinations = BTreeMap::<_, Vec<_>>::new();
    for thing in things {
        if thing.type_id == TELEPORT_DESTINATION {
            destinations.entry(thing.sector).or_default().push(
                TeleportDestination {
                    id: thing.id,
                    position: thing.position,
                    angle_degrees: thing.angle_degrees,
                },
            );
        }
    }
    destinations
}
