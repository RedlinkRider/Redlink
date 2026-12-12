use std::collections::{BTreeMap, BTreeSet};

use redlink_resources::MapNodeChild;

use super::super::spatial::{ThingGrid, build_line_grid, build_thing_grid};
use super::super::{
    ActorArena, CompatibilityProfile, KeyPickup, LineSpecial, MapPoint,
    PlayerStart, RuntimeLevel, RuntimeLine, RuntimeNode, RuntimeSector,
    RuntimeSectorId, RuntimeThing, RuntimeThingId, SkillLevel,
    TeleportDestination,
};
use crate::specials::{decode_line_special, decode_sector_special};

#[cfg(test)]
type TestLine = (MapPoint, MapPoint, Option<usize>, Option<usize>, u32);

impl RuntimeLevel {
    #[cfg(test)]
    pub(crate) fn test_level(
        sector_bounds: &[(f64, f64)],
        lines: &[TestLine],
        start: MapPoint,
    ) -> Self {
        let sectors: Vec<_> = sector_bounds
            .iter()
            .map(|&(floor_height, ceiling_height)| {
                RuntimeSector::new(floor_height, ceiling_height)
            })
            .collect();
        let lines: Vec<_> = lines
            .iter()
            .map(|&(start, end, front, back, flags)| RuntimeLine {
                start,
                end,
                front: front.map(RuntimeSectorId),
                back: back.map(RuntimeSectorId),
                flags,
                special: LineSpecial::NONE,
                tag: 0,
            })
            .collect();
        let (line_grid, overflow_lines) = build_line_grid(&lines);
        let blockmap_origin = super::super::blockmap::lowest_corner(
            lines.iter().flat_map(|line| [line.start, line.end]),
        );
        Self {
            initial_lines: lines.clone(),
            lines,
            line_grid,
            overflow_lines,
            thing_grid: ThingGrid::new(),
            overflow_blocking_things: Vec::new(),
            initial_sectors: sectors.clone(),
            sectors,
            subsector_sectors: vec![RuntimeSectorId(0)],
            seg_lines: Vec::new(),
            subsector_segs: Vec::new(),
            nodes: Vec::new(),
            player_starts: [
                Some(PlayerStart {
                    position: start,
                    height: 0.0,
                    angle_degrees: 0,
                    sector: RuntimeSectorId(0),
                }),
                None,
                None,
                None,
            ],
            things: Vec::new(),
            actors: ActorArena::new(blockmap_origin, (8, 8)),
            skill: SkillLevel::default(),
            monsters_enabled: true,
            fast: false,
            respawn: false,
            thing_collision_enabled: true,
            collected_things: BTreeSet::new(),
            thing_pickup_revision: 0,
            source_map: None,
            teleport_destinations: BTreeMap::new(),
            keys: Vec::new(),
            initial_keys: Vec::new(),
            profile: CompatibilityProfile::DEFAULT,
            random: crate::random::GameplayRandom::new_game(),
            reject: Vec::new(),
            monster_line_uses: Vec::new(),
            monster_line_crossings: Vec::new(),
            player_hits: Vec::new(),
            shot_lines: Vec::new(),
            monster_shot_lines: Vec::new(),
            kills: 0,
            blockmap_origin,
            map30: false,
            found_secrets: 0,
            level_tics: 0,
            player_angle_degrees: 0.0,
            player_shadow: false,
            ghost_monsters: true,
            missing_weapons: &[],
            boss_deaths: &[],
            boss_death_effects: Vec::new(),
            step_ids: Vec::new(),
            brain_targets: Vec::new(),
            brain_target_next: 0,
            brain_spit_toggle: false,
        }
    }

    #[cfg(test)]
    pub(crate) fn add_test_thing(
        &mut self,
        position: MapPoint,
        height: f64,
        type_id: u16,
        sector_index: usize,
    ) -> RuntimeThingId {
        let id = RuntimeThingId(self.things.len());
        self.things.push(RuntimeThing {
            id,
            position,
            height,
            angle_degrees: 0,
            type_id,
            flags: 0,
            sector: RuntimeSectorId(sector_index),
        });
        let (grid, overflow) =
            build_thing_grid(&self.things, redlink_resources::MapFormat::Doom);
        self.thing_grid = grid;
        self.overflow_blocking_things = overflow;
        id
    }
    /// Builds a test level whose point lookup follows explicit BSP nodes.
    ///
    /// Each node is `(origin, direction, right, left)`; the root is last,
    /// as in classic maps. `subsector_sectors` maps each leaf to a sector.
    #[cfg(test)]
    pub(crate) fn test_level_with_bsp(
        sector_bounds: &[(f64, f64)],
        lines: &[TestLine],
        nodes: &[(MapPoint, MapPoint, MapNodeChild, MapNodeChild)],
        subsector_sectors: &[usize],
        start: MapPoint,
    ) -> Self {
        let mut level = Self::test_level(sector_bounds, lines, start);
        level.nodes = nodes
            .iter()
            .map(|&(origin, direction, right, left)| RuntimeNode {
                origin,
                direction,
                right,
                left,
            })
            .collect();
        level.subsector_sectors =
            subsector_sectors.iter().copied().map(RuntimeSectorId).collect();
        let sector = level.point_sector(start).unwrap();
        if let Some(start) =
            level.player_starts.first_mut().and_then(Option::as_mut)
        {
            start.sector = sector;
        }
        level
    }

    /// Sets a test sector's light level and Doom-format special.
    #[cfg(test)]
    pub(crate) fn set_test_sector_light(
        &mut self,
        sector: usize,
        light_level: i32,
        special: i32,
    ) {
        self.sectors[sector].light_level = light_level;
        self.sectors[sector].special = decode_sector_special(
            special,
            redlink_resources::MapFormat::Doom,
            self.profile,
        );
    }

    /// Assigns each test subsector the lines of its segs.
    #[cfg(test)]
    pub(crate) fn set_test_subsector_lines(&mut self, subsectors: &[&[usize]]) {
        self.seg_lines.clear();
        self.subsector_segs.clear();
        for lines in subsectors {
            let first = self.seg_lines.len();
            self.seg_lines.extend(lines.iter().copied().map(Some));
            self.subsector_segs.push(first..self.seg_lines.len());
        }
    }

    /// Sets a test sector's tag.
    #[cfg(test)]
    pub(crate) fn set_test_sector_tag(&mut self, sector: usize, tag: i32) {
        self.sectors[sector].tag = tag;
    }

    /// Replaces the profile and retranslates every line special.
    #[cfg(test)]
    pub(crate) fn set_test_blockmap_origin(&mut self, origin: MapPoint) {
        self.blockmap_origin = origin;
        self.actors.set_origin(origin);
    }

    pub(crate) fn set_test_map30(&mut self) {
        self.map30 = true;
    }

    pub(crate) fn set_test_profile(&mut self, profile: CompatibilityProfile) {
        self.profile = profile;
        for line in &mut self.lines {
            line.special = decode_line_special(
                line.special.raw,
                redlink_resources::MapFormat::Doom,
                profile,
            );
        }
    }

    /// Assigns a Doom-format special, translated under the level's
    /// profile, to a test line.
    #[cfg(test)]
    pub(crate) fn set_test_line_special(&mut self, line: usize, special: i32) {
        self.lines[line].special = decode_line_special(
            special,
            redlink_resources::MapFormat::Doom,
            self.profile,
        );
    }

    /// Takes the damage of the monster hits on the player since the last
    /// call, in attack order.
    #[cfg(test)]
    pub(crate) fn take_player_damage(&mut self) -> Vec<u16> {
        self.take_player_hits().iter().map(|hit| hit.damage).collect()
    }

    /// Spawns a classic Doom monster of `type_id` at `position`.
    #[cfg(test)]
    pub(crate) fn add_test_monster(
        &mut self,
        position: MapPoint,
        type_id: u16,
    ) -> super::super::ActorId {
        let sector = self.point_sector(position).unwrap();
        let thing = self.add_test_thing(position, 0.0, type_id, sector.0);
        let thing = self.things[thing.0];
        let definition = crate::doom_monster_definition(type_id).unwrap();
        self.spawn_map_monster(&thing, definition).unwrap()
    }

    /// Sets a test line's flags.
    #[cfg(test)]
    pub(crate) fn set_test_line_flags(&mut self, line: usize, flags: u32) {
        self.lines[line].flags = flags;
    }

    /// Sets a test line's tag.
    #[cfg(test)]
    pub(crate) fn set_test_line_tag(&mut self, line: usize, tag: i32) {
        self.lines[line].tag = tag;
    }

    #[cfg(test)]
    pub(crate) fn set_test_teleport_destination(
        &mut self,
        position: MapPoint,
        angle_degrees: u16,
    ) {
        let sector = self.point_sector(position).unwrap();
        let id = RuntimeThingId(self.things.len());
        self.things.push(RuntimeThing {
            id,
            position,
            height: 0.0,
            angle_degrees,
            type_id: 14,
            flags: 0,
            sector,
        });
        self.teleport_destinations
            .entry(sector)
            .or_default()
            .push(TeleportDestination { id, position, angle_degrees });
    }

    #[cfg(test)]
    pub(crate) fn set_test_key(&mut self, position: MapPoint, type_id: u16) {
        let sector = self.point_sector(position).unwrap();
        let (color, item) = KeyPickup::kind(type_id).unwrap();
        let id = RuntimeThingId(self.things.len());
        self.things.push(RuntimeThing {
            id,
            position,
            height: 0.0,
            angle_degrees: 0,
            type_id,
            flags: 0,
            sector,
        });
        self.keys.push(KeyPickup { id, position, sector, color, item });
    }
}
