//! What actions can move, change or scroll on a map, for the renderer.

use std::collections::{BTreeMap, BTreeSet};

use super::{
    Activation, CeilingAction, FloorAction, LineAction, LineActivator,
    PlatformAction, SectorTarget, floor,
};
use crate::level::{RuntimeLevel, RuntimeSectorId};

/// Sectors an implemented action can move, by sector index.
///
/// Render geometry must exist for every configuration these sectors can
/// reach, including spans that have zero height when the map loads; pass
/// this set to the renderer when building the map mesh.
#[must_use]
pub fn movable_sectors(level: &RuntimeLevel) -> BTreeSet<usize> {
    let mut moving = BTreeSet::new();
    let mut changing_surfaces = None;
    for tag in level.boss_death_tags() {
        moving.extend(
            level.tagged_sectors(i32::from(tag)).map(RuntimeSectorId::index),
        );
    }
    for line in level.lines() {
        let Some(trigger) = line.special.trigger else { continue };
        if line.special.action == LineAction::Donut {
            for hole in level.tagged_sectors(line.tag) {
                if let Some((ring, _)) = floor::donut_sectors(level, hole) {
                    moving.extend([hole.index(), ring.index()]);
                }
            }
            continue;
        }
        if let LineAction::Ceiling(action) = line.special.action {
            if action != CeilingAction::Stop
                && (trigger.by_classic_player_crossing()
                    || (trigger.activation == Activation::Switch
                        && trigger.players))
            {
                moving.extend(
                    level.tagged_sectors(line.tag).map(RuntimeSectorId::index),
                );
            }
            continue;
        }
        if let LineAction::Stairs(_) = line.special.action {
            if trigger.by_classic_player_crossing()
                || (trigger.activation == Activation::Switch && trigger.players)
            {
                let changing = changing_surfaces
                    .get_or_insert_with(|| changing_floor_surfaces(level));
                floor::collect_stair_sectors(
                    level,
                    line.tag,
                    changing,
                    &mut moving,
                );
            }
            continue;
        }
        if let LineAction::Floor(_) = line.special.action {
            if trigger.by_classic_player_crossing()
                || trigger.by_classic_shot(LineActivator::Player)
                || (trigger.activation == Activation::Switch && trigger.players)
            {
                moving.extend(
                    level.tagged_sectors(line.tag).map(RuntimeSectorId::index),
                );
            }
            continue;
        }
        if let LineAction::Platform(action) = line.special.action {
            if !matches!(action, PlatformAction::Stop)
                && (trigger.by_classic_player_crossing()
                    || trigger.by_classic_shot(LineActivator::Player)
                    || (trigger.activation == Activation::Switch
                        && trigger.players))
            {
                moving.extend(
                    level.tagged_sectors(line.tag).map(RuntimeSectorId::index),
                );
            }
            continue;
        }
        let LineAction::Door(door) = line.special.action else { continue };
        match (trigger.activation, door.target) {
            (Activation::Manual, SectorTarget::BackSector) => {
                moving.extend(line.back.map(RuntimeSectorId::index));
            }
            (Activation::Switch, SectorTarget::Tagged) => moving.extend(
                level.tagged_sectors(line.tag).map(RuntimeSectorId::index),
            ),
            (Activation::Walk, SectorTarget::Tagged)
                if trigger.by_classic_player_crossing() =>
            {
                moving.extend(
                    level.tagged_sectors(line.tag).map(RuntimeSectorId::index),
                );
            }
            (Activation::Gun, SectorTarget::Tagged)
                if trigger.by_classic_shot(LineActivator::Player) =>
            {
                moving.extend(
                    level.tagged_sectors(line.tag).map(RuntimeSectorId::index),
                );
            }
            _ => {}
        }
    }
    moving
}

/// Texels per tic each front sidedef scrolls, by decoded sidedef index, for
/// the lines whose action scrolls their wall.
#[must_use]
pub fn scrolling_sides(level: &RuntimeLevel) -> BTreeMap<usize, u32> {
    let mut sides = BTreeMap::<usize, u32>::new();
    let Some(map) = level.source_map() else { return sides };
    for (decoded, line) in map.linedefs().zip(level.lines()) {
        if let (Some(side), LineAction::ScrollWall { texels_per_tic }) =
            (decoded.front, line.special.action)
        {
            let rate = sides.entry(side).or_default();
            *rate = rate.saturating_add(u32::from(texels_per_tic));
        }
    }
    sides
}

/// Sectors whose rendered floor flats can change during play.
#[must_use]
pub fn changing_floor_surfaces(level: &RuntimeLevel) -> BTreeSet<usize> {
    let mut sectors = BTreeSet::new();
    for line in level.lines() {
        if line.special.action == LineAction::Donut {
            sectors.extend(level.tagged_sectors(line.tag).filter_map(|hole| {
                floor::donut_sectors(level, hole).map(|(ring, _)| ring.index())
            }));
        }
        if matches!(
            line.special.action,
            LineAction::Platform(
                PlatformAction::RaiseByAndChange { .. }
                    | PlatformAction::RaiseToNextAndChange
            ) | LineAction::Floor(
                FloorAction::RaiseByAndCopyFront { .. }
                    | FloorAction::LowerToLowestAndCopyNeighbour
            )
        ) {
            sectors.extend(
                level.tagged_sectors(line.tag).map(RuntimeSectorId::index),
            );
        }
    }
    sectors
}
