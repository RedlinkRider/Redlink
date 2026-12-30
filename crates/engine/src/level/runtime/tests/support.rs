use redlink_resources::MapNodeChild;

use super::super::grid::build_thing_grid;
use super::super::moving::lift_tags;
use super::super::parts::{LevelParts, RuntimeSubsectors};
use super::super::sector_index::SectorIndex;
use super::super::{
    BossDeathSpecial, CompatibilityProfile, Definitions, KeyPickup,
    LineSpecial, MapPoint, PlayerStart, RuntimeLevel, RuntimeLine, RuntimeNode,
    RuntimeSector, RuntimeSectorId, RuntimeThing, RuntimeThingId, SkillLevel,
    TeleportDestination,
};
use crate::compat::{CompatLevel, GameFamily};
use crate::level::deep_water::water_controls;
use crate::level::friction::sector_friction;
use crate::level::light_transfer::borrowed_lights;
use crate::level::sector_colormap::start_sector_colormaps;
use crate::specials::{decode_line_special, decode_sector_special};
use redlink_definitions::GameDefinitions;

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
                front_sidedef: None,
                front_offsets: [0; 2],
                back_sidedef: None,
            })
            .collect();
        let blockmap_origin = super::super::blockmap::lowest_corner(
            lines.iter().flat_map(|line| [line.start, line.end]),
        );
        let mut level = Self::new(LevelParts {
            lines,
            sectors,
            subsectors: RuntimeSubsectors {
                sectors: vec![RuntimeSectorId(0)],
                ..RuntimeSubsectors::default()
            },
            nodes: Vec::new(),
            things: Vec::new(),
            blockmap_origin,
            blockmap_size: (8, 8),
            profile: CompatibilityProfile::DEFAULT,
            definitions: GameDefinitions::builtin(),
        });
        level.player_starts[0] = Some(PlayerStart {
            position: start,
            height: 0.0,
            angle_degrees: 0,
            sector: RuntimeSectorId(0),
        });
        level
    }

    /// Changes the definitions of the level, first the built-in ones.
    #[cfg(test)]
    pub(crate) fn patch_test_definitions(
        &mut self,
        change: impl FnOnce(&mut GameDefinitions),
    ) {
        let mut game = self.definitions().clone();
        change(&mut game);
        self.definitions = Definitions(Box::leak(Box::new(game)));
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
            build_thing_grid(self.definitions(), &self.things);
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

    /// Gives a test line a back side in `sector`.
    #[cfg(test)]
    pub(crate) fn set_test_line_back(&mut self, line: usize, sector: usize) {
        self.lines[line].back = Some(RuntimeSectorId(sector));
        self.index_test_sectors();
    }

    /// Sets a test sector's floor and ceiling heights.
    #[cfg(test)]
    pub(crate) fn set_test_planes(
        &mut self,
        sector: usize,
        (floor, ceiling): (f64, f64),
    ) {
        self.sectors[sector].floor_height = floor;
        self.sectors[sector].ceiling_height = ceiling;
    }

    /// Sets a test sector's tag.
    #[cfg(test)]
    pub(crate) fn set_test_sector_tag(&mut self, sector: usize, tag: i32) {
        self.sectors[sector].tag = tag;
        self.index_test_sectors();
    }

    /// Looks up the lines and tags of the sectors again after a change.
    #[cfg(test)]
    fn index_test_sectors(&mut self) {
        self.sector_index = SectorIndex::new(&self.lines, &self.sectors);
    }

    /// Gives every sector the friction that a line of `length` sets.
    #[cfg(test)]
    pub(crate) fn set_test_friction(&mut self, length: f64) {
        self.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            CompatLevel::Boom,
        ));
        let mut line = self.lines[0].clone();
        line.special = decode_line_special(
            223,
            redlink_resources::MapFormat::Doom,
            self.profile,
        );
        (line.start, line.tag) = (MapPoint { x: 0.0, y: 0.0 }, 223);
        line.end = MapPoint { x: length, y: 0.0 };
        for sector in &mut self.sectors {
            (sector.tag, sector.special.friction) = (223, true);
        }
        self.sector_friction = sector_friction(&[line], &self.sectors);
    }

    #[cfg(test)]
    pub(crate) fn set_test_blockmap_origin(&mut self, origin: MapPoint) {
        self.blockmap_origin = origin;
        self.actors.set_origin(origin);
    }

    /// Starts a game that spawns the level's things, as that of a Doom-format
    /// map does.
    #[cfg(test)]
    pub(crate) fn start_test_doom_game(&mut self, skill: SkillLevel) {
        self.map_format = Some(redlink_resources::MapFormat::Doom);
        self.start_new_game(skill);
        self.map_format = None;
    }

    /// Makes the things' skill flags count, as in a Doom-format map.
    pub(crate) fn set_test_doom_format(&mut self) {
        self.map_format = Some(redlink_resources::MapFormat::Doom);
    }

    pub(crate) fn set_test_map30(&mut self) {
        self.map30 = true;
    }

    /// Changes the skill of a running level.
    pub(crate) fn set_test_skill(&mut self, skill: SkillLevel) {
        self.skill = skill;
    }

    /// Sets whether monsters are fast and whether they respawn.
    pub(crate) fn set_test_monster_options(
        &mut self,
        fast: bool,
        respawn: bool,
    ) {
        self.fast = fast;
        self.respawn = respawn;
    }

    /// Changes the definitions for the actors that spawn from now on.
    pub(crate) fn set_test_definitions(
        &mut self,
        game: &'static GameDefinitions,
    ) {
        self.definitions = Definitions(game);
    }

    /// Sets this map's boss death specials.
    pub(crate) fn set_test_boss_deaths(
        &mut self,
        specials: &'static [BossDeathSpecial],
    ) {
        self.boss_deaths = specials;
    }

    /// Replaces the profile and retranslates every line special.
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

    /// Makes the level as it is now the one its map starts with.
    pub(crate) fn set_test_start(&mut self) {
        start_sector_colormaps(&self.lines, &mut self.sectors);
        self.initial_lines.clone_from(&self.lines);
        self.initial_sectors.clone_from(&self.sectors);
        self.sector_friction = sector_friction(&self.lines, &self.sectors);
        self.borrowed_lights = borrowed_lights(&self.lines, &self.sectors);
        self.water_controls = water_controls(&self.lines, &self.sectors);
        self.lift_tags = lift_tags(&self.lines);
    }

    /// Puts a switch texture on the front side of a test line.
    #[cfg(test)]
    pub(crate) fn set_test_switch_texture(&mut self, line: usize) {
        self.switch_lines.insert(line);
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
        let definition = self.definitions().map_actor(type_id).unwrap();
        self.spawn_map_monster(&thing, definition).unwrap()
    }

    /// Sets a test line's flags.
    #[cfg(test)]
    pub(crate) fn set_test_line_flags(&mut self, line: usize, flags: u32) {
        self.lines[line].flags = flags;
    }

    /// Exchanges the ends and sides of a test line.
    #[cfg(test)]
    pub(crate) fn flip_test_line(&mut self, line: usize) {
        let line = &mut self.lines[line];
        std::mem::swap(&mut line.start, &mut line.end);
        std::mem::swap(&mut line.front, &mut line.back);
    }

    /// Gives a test line a front sidedef with texture offsets.
    #[cfg(test)]
    pub(crate) fn set_test_line_sidedef(
        &mut self,
        line: usize,
        sidedef: usize,
        offsets: [i32; 2],
    ) {
        self.lines[line].front_sidedef = Some(sidedef);
        self.lines[line].front_offsets = offsets;
    }

    /// Gives a test line a back sidedef.
    #[cfg(test)]
    pub(crate) fn set_test_line_back_sidedef(
        &mut self,
        line: usize,
        sidedef: usize,
    ) {
        self.lines[line].back_sidedef = Some(sidedef);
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
    pub(crate) fn set_test_key(
        &mut self,
        position: MapPoint,
        type_id: u16,
    ) -> RuntimeThingId {
        let sector = self.point_sector(position).unwrap();
        let (color, item) =
            crate::things::key_kind(self.definitions(), type_id).unwrap();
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
        id
    }
}
