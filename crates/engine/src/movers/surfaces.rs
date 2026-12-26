//! What actions can move, change or scroll on a map, for the renderer.

use std::collections::{BTreeMap, BTreeSet};

use super::{floor, target_sectors};
use crate::level::{RuntimeLevel, RuntimeLine, RuntimeSectorId};
use crate::scroll::{ScrolledSurface, Scrollers};
use crate::specials::{
    Activation, CeilingAction, CeilingMove, FloorAction, LineAction,
    PlatformAction, ScrollAction, SectorTarget,
};

/// Sectors an implemented action can move, by sector index.
///
/// Render geometry must exist for every configuration these sectors can
/// reach, including spans that have zero height when the map loads; pass
/// this set to the renderer when building the map mesh.
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_engine::{
///     changing_ceiling_surfaces, changing_floor_surfaces, movable_sectors, scrolling_sides,
///     scrolling_surfaces,
/// };
///
/// let level = room::level()?;
/// // Only the door moves; no flat changes and no wall scrolls.
/// assert!(movable_sectors(&level).into_iter().eq([1]));
/// assert!(changing_floor_surfaces(&level).is_empty());
/// assert!(changing_ceiling_surfaces(&level).is_empty());
/// assert!(scrolling_sides(&level).is_empty());
/// assert!(scrolling_surfaces(&level).is_empty());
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
            _ if !trigger.players => {}
            LineAction::Stairs(stairs) => {
                let changing = changing_surfaces
                    .get_or_insert_with(|| changing_floor_surfaces(level));
                floor::collect_stair_sectors(
                    level,
                    line,
                    stairs,
                    changing,
                    &mut moving,
                );
            }
            LineAction::Ceiling(CeilingAction::Stop)
            | LineAction::Platform(PlatformAction::Stop) => {}
            LineAction::Door(_)
            | LineAction::Ceiling(_)
            | LineAction::Floor(_)
            | LineAction::Platform(_)
            | LineAction::Elevator(_) => {
                moving.extend(target_indices(level, line));
            }
            _ => {}
        }
    }
    moving
}

fn tagged_indices(
    level: &RuntimeLevel,
    tag: i32,
) -> impl Iterator<Item = usize> {
    level.tagged_sectors(tag).map(RuntimeSectorId::index)
}

fn target_indices(
    level: &RuntimeLevel,
    line: &RuntimeLine,
) -> impl Iterator<Item = usize> {
    target_sectors(level, line).into_iter().map(RuntimeSectorId::index)
}

/// Texels per tic each front sidedef scrolls to the left, by decoded sidedef
/// index, for Doom's scrolling lines. See the [example](movable_sectors).
#[must_use]
pub fn scrolling_sides(level: &RuntimeLevel) -> BTreeMap<usize, u32> {
    let mut sides = BTreeMap::<usize, u32>::new();
    for line in level.lines() {
        let LineAction::Scroll(ScrollAction::Wall { texels_per_tic }) =
            line.special.action
        else {
            continue;
        };
        if let (Some(side), Ok(texels)) =
            (line.front_sidedef, u32::try_from(texels_per_tic))
        {
            let rate = sides.entry(side).or_default();
            *rate = rate.saturating_add(texels);
        }
    }
    sides
}

/// Everything whose texture scrolls during play. The
/// [offsets](crate::SectorMovers::scroll_offsets) name these surfaces and no
/// other. See the [example](movable_sectors).
#[must_use]
pub fn scrolling_surfaces(level: &RuntimeLevel) -> BTreeSet<ScrolledSurface> {
    let scrollers = Scrollers::new(level);
    scrollers.offsets(1.0).map(|(surface, _)| surface).collect()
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
            ) | LineAction::Floor(FloorAction { change: Some(_), .. })
                | LineAction::ChangeFloor(_)
        ) {
            sectors.extend(target_indices(level, line));
        }
    }
    sectors
}

/// Sectors whose rendered ceiling flats can change during play.
/// See the [example](movable_sectors).
#[must_use]
pub fn changing_ceiling_surfaces(level: &RuntimeLevel) -> BTreeSet<usize> {
    level
        .lines()
        .filter(|line| {
            matches!(
                line.special.action,
                LineAction::Ceiling(CeilingAction::Move(CeilingMove {
                    change: Some(_),
                    ..
                }))
            )
        })
        .flat_map(|line| target_indices(level, line))
        .collect()
}
