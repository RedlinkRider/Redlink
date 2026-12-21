//! What actions can move, change or scroll on a map, for the renderer.

use std::collections::{BTreeMap, BTreeSet};

use super::floor;
use crate::level::{RuntimeLevel, RuntimeSectorId};
use crate::specials::{
    Activation, CeilingAction, FloorAction, LineAction, LineActivator,
    PlatformAction, SectorTarget, Trigger,
};

/// Sectors an implemented action can move, by sector index.
///
/// Render geometry must exist for every configuration these sectors can
/// reach, including spans that have zero height when the map loads; pass
/// this set to the renderer when building the map mesh.
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_engine::{changing_floor_surfaces, movable_sectors, scrolling_sides};
///
/// let level = room::level()?;
/// // Only the door moves; no floor changes its flat and no wall scrolls.
/// assert!(movable_sectors(&level).into_iter().eq([1]));
/// assert!(changing_floor_surfaces(&level).is_empty());
/// assert!(scrolling_sides(&level).is_empty());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn movable_sectors(level: &RuntimeLevel) -> BTreeSet<usize> {
    let mut moving = BTreeSet::new();
    let mut changing_surfaces = None;
    for tag in level.boss_death_tags() {
        moving.extend(tagged_indices(level, tag.into()));
    }
    for line in level.lines() {
        let Some(trigger) = line.special.trigger else { continue };
        match line.special.action {
            LineAction::Donut => {
                for hole in level.tagged_sectors(line.tag) {
                    if let Some((ring, _)) = floor::donut_sectors(level, hole) {
                        moving.extend([hole.index(), ring.index()]);
                    }
                }
            }
            LineAction::Door(door)
                if door.target == SectorTarget::BackSector =>
            {
                if trigger.activation == Activation::Manual {
                    moving.extend(line.back.map(RuntimeSectorId::index));
                }
            }
            _ if !started_by_player(trigger) => {}
            LineAction::Stairs(_) => {
                let changing = changing_surfaces
                    .get_or_insert_with(|| changing_floor_surfaces(level));
                floor::collect_stair_sectors(
                    level,
                    line.tag,
                    changing,
                    &mut moving,
                );
            }
            LineAction::Ceiling(CeilingAction::Stop)
            | LineAction::Platform(PlatformAction::Stop) => {}
            LineAction::Door(_)
            | LineAction::Ceiling(_)
            | LineAction::Floor(_)
            | LineAction::Platform(_) => {
                moving.extend(tagged_indices(level, line.tag));
            }
            _ => {}
        }
    }
    moving
}

fn started_by_player(trigger: Trigger) -> bool {
    trigger.by_classic_player_crossing()
        || trigger.by_classic_shot(LineActivator::Player)
        || (trigger.activation == Activation::Switch && trigger.players)
}

fn tagged_indices(
    level: &RuntimeLevel,
    tag: i32,
) -> impl Iterator<Item = usize> {
    level.tagged_sectors(tag).map(RuntimeSectorId::index)
}

/// Texels per tic each front sidedef scrolls, by decoded sidedef index, for the
/// lines whose action scrolls their wall. See the [example](movable_sectors).
#[must_use]
pub fn scrolling_sides(level: &RuntimeLevel) -> BTreeMap<usize, u32> {
    let mut sides = BTreeMap::<usize, u32>::new();
    for line in level.lines() {
        if let (Some(side), LineAction::ScrollWall { texels_per_tic }) =
            (line.front_sidedef, line.special.action)
        {
            let rate = sides.entry(side).or_default();
            *rate = rate.saturating_add(u32::from(texels_per_tic));
        }
    }
    sides
}

/// Sectors whose rendered floor flats can change during play.
/// See the [example](movable_sectors).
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
            sectors.extend(tagged_indices(level, line.tag));
        }
    }
    sectors
}
