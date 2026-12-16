use super::{PLAYER_HEIGHT, PLAYER_RADIUS, PlayerVector, offset_between};
use crate::level::{
    ActorId, MapPoint, RuntimeLevel, RuntimeLine, RuntimeSectorId,
};
use crate::things::{DoomThingSpawnHeight, doom_thing_appearance};

pub(super) const BLOCKING_LINE: u32 = 0x0001;
/// Margin by which a line may overlap the nominal radius without touching.
///
/// Classic Doom treats a body resting exactly flush against a line as not
/// touching it. Its fixed-point positions are almost never exactly flush,
/// so a passage exactly as wide as the body stops it in practice. The
/// margin is the original's position step, enough to absorb floating-point
/// rounding without letting a wall-hugging body into such a passage.
pub(super) const CONTACT_TOLERANCE: f64 = 1.0 / 65536.0;

/// Why a [`PositionCheck`] cannot admit the player cylinder.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PositionBlockReason {
    OneSided,
    ExplicitlyBlocking,
    ClosedOpening,
}

/// Geometry clearance at a potential body location.
///
/// `floor_z` and `ceiling_z` combine the containing sector with every
/// touched two-sided line, whether or not the body fits. `blocking_line` is
/// the nearest touched line that rejects the body outright; equally near
/// lines resolve to the lowest [`RuntimeLevel`] line index.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PositionCheck {
    pub sector: RuntimeSectorId,
    pub floor_z: f64,
    pub ceiling_z: f64,
    pub blocking_line: Option<usize>,
    pub blocking_reason: Option<PositionBlockReason>,
    pub floor_constraint_line: Option<usize>,
    pub ceiling_constraint_line: Option<usize>,
}
impl PositionCheck {
    #[must_use]
    pub const fn fits(self) -> bool {
        self.blocking_line.is_none()
    }
}

/// A body's geometry for a read-only position query.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PositionQueryInput {
    pub position: MapPoint,
    pub feet_z: f64,
    pub radius: f64,
    pub height: f64,
    /// Actor whose own collision body should be ignored, usually the mover.
    pub ignore_actor: Option<ActorId>,
    /// Whether the body is a missile, which passes over and under other
    /// bodies even when the level's things are infinitely tall.
    pub missile: bool,
}

/// Geometry, actor overlap, drop-off and linedef contact at a body position.
#[derive(Clone, Debug, PartialEq)]
pub struct PositionQueryResult {
    pub geometry: PositionCheck,
    /// Lowest floor reached by the body radius, including the base sector.
    pub dropoff_z: f64,
    /// Linedef that supplied `dropoff_z`, if it is lower than the base floor.
    pub dropoff_line: Option<usize>,
    /// Nearest overlapping solid dynamic actor, if any.
    pub blocking_actor: Option<ActorId>,
    /// Every linedef touched by the body's horizontal radius, in index order.
    pub contacted_lines: crate::level::LineCandidates,
}

impl PositionQueryResult {
    /// Whether geometry and dynamic actors admit the body at this position.
    #[must_use]
    pub const fn fits(&self) -> bool {
        self.geometry.fits() && self.blocking_actor.is_none()
    }
}

/// Checks a body against map geometry and live dynamic actor bodies without
/// changing either. `None` means the point lies outside map topology or the
/// query bounds are invalid.
#[must_use]
pub fn query_position(
    level: &RuntimeLevel,
    input: PositionQueryInput,
) -> Option<PositionQueryResult> {
    if !input.position.x.is_finite()
        || !input.position.y.is_finite()
        || !input.feet_z.is_finite()
        || !input.radius.is_finite()
        || input.radius < 0.0
        || !input.height.is_finite()
        || input.height < 0.0
    {
        return None;
    }
    let candidates = level.line_candidates(
        MapPoint {
            x: input.position.x - input.radius,
            y: input.position.y - input.radius,
        },
        MapPoint {
            x: input.position.x + input.radius,
            y: input.position.y + input.radius,
        },
    );
    let sector = level.point_sector(input.position).ok()?;
    let base = level.sector(sector)?;
    let mut geometry = PositionCheck {
        sector,
        floor_z: base.floor_height,
        ceiling_z: base.ceiling_height,
        blocking_line: None,
        blocking_reason: None,
        floor_constraint_line: None,
        ceiling_constraint_line: None,
    };
    let mut nearest_blocking_line = f64::INFINITY;
    let mut dropoff_z = base.floor_height;
    let mut dropoff_line = None;
    let mut contacted_lines = crate::level::LineCandidates::default();
    for index in candidates {
        let line = level.line(index)?;
        let (distance, _) =
            box_segment_contact(input.position, line.start, line.end);
        if distance >= input.radius - CONTACT_TOLERANCE {
            continue;
        }
        contacted_lines.push(index);
        let reason = match line_opening(level, line) {
            Err(reason) => Some(reason),
            Ok((floor, ceiling)) => {
                if floor > geometry.floor_z {
                    geometry.floor_z = floor;
                    geometry.floor_constraint_line = Some(index);
                }
                if ceiling < geometry.ceiling_z {
                    geometry.ceiling_z = ceiling;
                    geometry.ceiling_constraint_line = Some(index);
                }
                (ceiling - floor < input.height)
                    .then_some(PositionBlockReason::ClosedOpening)
            }
        };
        if let Some(reason) = reason
            && distance < nearest_blocking_line
        {
            nearest_blocking_line = distance;
            geometry.blocking_line = Some(index);
            geometry.blocking_reason = Some(reason);
        }
        if let (Some(front), Some(back)) = (line.front, line.back) {
            let front_floor = level.sector(front)?.floor_height;
            let back_floor = level.sector(back)?.floor_height;
            let adjacent_drop = front_floor.min(back_floor);
            if adjacent_drop < dropoff_z {
                dropoff_z = adjacent_drop;
                dropoff_line = Some(index);
            }
        }
    }
    let vertical_top = input.feet_z + input.height;
    let any_height = infinitely_tall(level, input.missile);
    let blocking_actor = level
        .actors_near(input.position, input.radius)
        .filter(|actor| {
            actor.is_solid() && Some(actor.id()) != input.ignore_actor
        })
        .filter(|actor| {
            any_height
                || (input.feet_z < actor.feet_z() + actor.height()
                    && actor.feet_z() < vertical_top)
        })
        .filter_map(|actor| {
            let dx = input.position.x - actor.position().x;
            let dy = input.position.y - actor.position().y;
            let reach =
                (input.radius + actor.radius() - CONTACT_TOLERANCE).max(0.0);
            (dx.abs() < reach && dy.abs() < reach)
                .then_some((dx * dx + dy * dy, actor.id()))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        .map(|(_, id)| id);
    Some(PositionQueryResult {
        geometry,
        dropoff_z,
        dropoff_line,
        blocking_actor,
        contacted_lines,
    })
}

/// Checks collision without changing the level or player. `None` means the destination is outside topology.
#[must_use]
pub fn check_position(
    level: &RuntimeLevel,
    position: MapPoint,
) -> Option<PositionCheck> {
    if !position.x.is_finite() || !position.y.is_finite() {
        return None;
    }
    let candidates = level.line_candidates(
        MapPoint {
            x: position.x - PLAYER_RADIUS,
            y: position.y - PLAYER_RADIUS,
        },
        MapPoint {
            x: position.x + PLAYER_RADIUS,
            y: position.y + PLAYER_RADIUS,
        },
    );
    check_position_with_lines(level, position, candidates.into_iter())
}

/// The floor and ceiling of the sector at `position` alone, as a body
/// that passes through walls takes them. Source: `MF_NOCLIP` in
/// `P_CheckPosition`.
pub(super) fn sector_position(
    level: &RuntimeLevel,
    position: MapPoint,
) -> Option<PositionCheck> {
    if !position.x.is_finite() || !position.y.is_finite() {
        return None;
    }
    check_position_with_lines(level, position, std::iter::empty())
}

fn check_position_with_lines(
    level: &RuntimeLevel,
    position: MapPoint,
    lines: impl Iterator<Item = usize>,
) -> Option<PositionCheck> {
    let sector = level.point_sector(position).ok()?;
    let base = level.sector(sector)?;
    let mut result = PositionCheck {
        sector,
        floor_z: base.floor_height,
        ceiling_z: base.ceiling_height,
        blocking_line: None,
        blocking_reason: None,
        floor_constraint_line: None,
        ceiling_constraint_line: None,
    };
    let mut nearest_blocking = f64::INFINITY;
    for index in lines {
        let line = level.line(index)?;
        let (distance, _) = box_segment_contact(position, line.start, line.end);
        if distance >= PLAYER_RADIUS - CONTACT_TOLERANCE {
            continue;
        }
        let reason = match line_opening(level, line) {
            Err(reason) => Some(reason),
            Ok((floor, ceiling)) => {
                if floor > result.floor_z {
                    result.floor_z = floor;
                    result.floor_constraint_line = Some(index);
                }
                if ceiling < result.ceiling_z {
                    result.ceiling_z = ceiling;
                    result.ceiling_constraint_line = Some(index);
                }
                (ceiling - floor < PLAYER_HEIGHT)
                    .then_some(PositionBlockReason::ClosedOpening)
            }
        };
        if let Some(reason) = reason
            && distance < nearest_blocking
        {
            nearest_blocking = distance;
            result.blocking_line = Some(index);
            result.blocking_reason = Some(reason);
        }
    }
    Some(result)
}

/// Vertical opening `(floor, ceiling)` through a line, or why none exists.
fn line_opening(
    level: &RuntimeLevel,
    line: &RuntimeLine,
) -> Result<(f64, f64), PositionBlockReason> {
    let (Some(front), Some(back)) = (line.front, line.back) else {
        return Err(PositionBlockReason::OneSided);
    };
    if line.flags & BLOCKING_LINE != 0 {
        return Err(PositionBlockReason::ExplicitlyBlocking);
    }
    let (Some(front), Some(back)) = (level.sector(front), level.sector(back))
    else {
        return Err(PositionBlockReason::ClosedOpening);
    };
    Ok((
        front.floor_height.max(back.floor_height),
        front.ceiling_height.min(back.ceiling_height),
    ))
}

/// Unit direction from an overlapping solid map Thing toward the attempted
/// player position. Its square bounds come from the Doom object definition.
pub(super) fn blocking_thing_normal(
    level: &RuntimeLevel,
    position: MapPoint,
    feet_z: f64,
    displacement: PlayerVector,
) -> Option<PlayerVector> {
    let thing = overlapping_solid_thing(
        level,
        position,
        feet_z,
        PLAYER_RADIUS,
        PLAYER_HEIGHT,
        false,
    )?;
    let offset = offset_between(thing, position);
    if offset.length() > 0.0 {
        return Some(square_normal(offset));
    }
    let displacement_length = displacement.length();
    Some(if displacement_length > 0.0 {
        displacement.scale(-1.0 / displacement_length)
    } else {
        PlayerVector::ZERO
    })
}

/// Position of the first solid map Thing overlapping a body's box. Its
/// square bounds come from the Doom object definition; its height counts
/// only for a missile or when things are not infinitely tall.
pub(crate) fn overlapping_solid_thing(
    level: &RuntimeLevel,
    position: MapPoint,
    feet_z: f64,
    radius: f64,
    height: f64,
    missile: bool,
) -> Option<MapPoint> {
    let any_height = infinitely_tall(level, missile);
    let candidates = level.thing_candidates(
        MapPoint { x: position.x - radius, y: position.y - radius },
        MapPoint { x: position.x + radius, y: position.y + radius },
    );
    let top = feet_z + height;
    for thing in candidates {
        let Some(appearance) =
            doom_thing_appearance(thing.type_id).filter(|appearance| {
                appearance.blocking
                    && appearance.blocking_radius > 0
                    && appearance.blocking_height > 0
            })
        else {
            continue;
        };
        let Some(sector) = level.sector(thing.sector) else { continue };
        let object_bottom = match appearance.spawn_height {
            DoomThingSpawnHeight::Floor => sector.floor_height + thing.height,
            DoomThingSpawnHeight::Ceiling { object_height } => {
                sector.ceiling_height - f64::from(object_height) - thing.height
            }
        };
        let object_top = object_bottom + f64::from(appearance.blocking_height);
        if !any_height && (object_bottom > top || object_top < feet_z) {
            continue;
        }
        let combined_radius = radius + f64::from(appearance.blocking_radius);
        let offset = offset_between(thing.position, position);
        let reach = combined_radius - CONTACT_TOLERANCE;
        if offset.x.abs() < reach && offset.y.abs() < reach {
            return Some(thing.position);
        }
    }
    None
}

/// Whether bodies block one another whatever their heights. Source:
/// `PIT_CheckThing`, which compares heights only for missiles.
fn infinitely_tall(level: &RuntimeLevel, missile: bool) -> bool {
    // QUIRK: as in `PIT_CheckThing`. Switched by `infinitely_tall_things`.
    !missile && level.profile().flags.infinitely_tall_things
}

/// Unit direction away from an overlapping solid dynamic actor.
pub(super) fn blocking_actor_normal(
    level: &RuntimeLevel,
    position: MapPoint,
    feet_z: f64,
    displacement: PlayerVector,
    ignore: Option<ActorId>,
) -> Option<PlayerVector> {
    let query = query_position(
        level,
        PositionQueryInput {
            position,
            feet_z,
            radius: PLAYER_RADIUS,
            height: PLAYER_HEIGHT,
            ignore_actor: ignore,
            missile: false,
        },
    )?;
    let id = query.blocking_actor?;
    let actor = level.actor(id)?;
    let offset = offset_between(actor.position(), position);
    if offset.length() > 0.0 {
        Some(square_normal(offset))
    } else {
        let length = displacement.length();
        Some(if length > 0.0 {
            displacement.scale(-1.0 / length)
        } else {
            PlayerVector { x: 1.0, y: 0.0 }
        })
    }
}

/// The axis-aligned unit direction of `offset`'s larger component: the side
/// of a square body that was hit.
pub(super) fn square_normal(offset: PlayerVector) -> PlayerVector {
    if offset.x.abs() >= offset.y.abs() {
        PlayerVector { x: offset.x.signum(), y: 0.0 }
    } else {
        PlayerVector { x: 0.0, y: offset.y.signum() }
    }
}

/// Half the side of the smallest square around `point` that touches the
/// segment, and where along the segment it touches, as a `0..=1` fraction.
/// A body's square box touches a line when this is below its radius, as
/// `PIT_CheckLine` tests with `P_BoxOnLineSide`. A touch along a stretch
/// parallel to a side of the box reports a point inside the segment.
pub(super) fn box_segment_contact(
    point: MapPoint,
    start: MapPoint,
    end: MapPoint,
) -> (f64, f64) {
    let a = offset_between(point, start);
    let d = offset_between(start, end);
    let reach = |t: f64| (a.x + t * d.x).abs().max((a.y + t * d.y).abs());
    let solve = |numerator: f64, denominator: f64| {
        (denominator != 0.0).then(|| numerator / denominator)
    };
    [
        solve(-a.x, d.x),
        solve(-a.y, d.y),
        solve(a.y - a.x, d.x - d.y),
        solve(-(a.x + a.y), d.x + d.y),
        Some(0.0),
        Some(1.0),
    ]
    .into_iter()
    .flatten()
    .map(|t| t.clamp(0.0, 1.0))
    .map(|t| (reach(t), t))
    .fold((f64::INFINITY, 0.0), |best, (distance, t)| {
        let inside = t > 0.0 && t < 1.0;
        if distance < best.0 || (distance == best.0 && inside) {
            (distance, t)
        } else {
            best
        }
    })
}
