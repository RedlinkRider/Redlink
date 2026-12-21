//! Body and line checks at a position: the floor and ceiling a body would
//! have there, what blocks it, and the things and actors it overlaps.

use super::{PLAYER_HEIGHT, PLAYER_RADIUS, PlayerVector, offset_between};
use crate::level::{
    ActorId, MapPoint, Opening, RuntimeLevel, RuntimeLine, RuntimeSectorId,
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
pub(super) enum PositionBlockReason {
    /// A one-sided linedef blocks the body.
    OneSided,
    /// The linedef has the blocking flag set.
    ExplicitlyBlocking,
    /// The opening between the adjoining sectors is closed.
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
    /// Sector containing the queried position.
    pub sector: RuntimeSectorId,
    /// Floor height available to the body, in map units.
    pub floor_z: f64,
    /// Ceiling height available to the body, in map units.
    pub ceiling_z: f64,
    /// Linedef that blocks the position, if any.
    pub blocking_line: Option<usize>,
    /// Reason movement is blocked, if any.
    pub(super) blocking_reason: Option<PositionBlockReason>,
    /// Linedef that constrains the floor height, if any.
    pub floor_constraint_line: Option<usize>,
    /// Linedef that constrains the ceiling height, if any.
    pub ceiling_constraint_line: Option<usize>,
}
impl PositionCheck {
    #[must_use]
    /// Whether the body fits within the queried opening.
    /// See the [example](query_position).
    pub const fn fits(self) -> bool {
        self.blocking_line.is_none()
    }
}

/// A body's geometry for a read-only position query.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PositionQueryInput {
    /// Horizontal position to check in map coordinates.
    pub position: MapPoint,
    /// Feet height to check in map units.
    pub feet_z: f64,
    /// Collision radius used for overlap and line checks.
    pub radius: f64,
    /// Body height used to check vertical clearance.
    pub height: f64,
    /// Actor whose own collision body should be ignored, usually the mover.
    pub ignore_actor: Option<ActorId>,
    /// Whether the body is a missile, which passes over and under other
    /// bodies even when the level's things are infinitely tall.
    pub missile: bool,
}

impl PositionQueryInput {
    /// Describes a standing player's collision cylinder at the supplied map position.
    ///
    /// ```
    /// use redlink_engine::{PlayerBody, PositionQueryInput, RuntimeLevel, query_position};
    ///
    /// fn contacts(level: &RuntimeLevel, player: &PlayerBody) -> Option<usize> {
    ///     let input = PositionQueryInput::player(player.position(), player.feet_z());
    ///     let result = query_position(level, input)?;
    ///     Some(result.contacted_lines().len())
    /// }
    /// ```
    #[must_use]
    pub const fn player(position: MapPoint, feet_z: f64) -> Self {
        Self {
            position,
            feet_z,
            radius: PLAYER_RADIUS,
            height: PLAYER_HEIGHT,
            ignore_actor: None,
            missile: false,
        }
    }
}

/// Geometry, actor overlap, drop-off and linedef contact at a body position.
#[derive(Clone, Debug, PartialEq)]
pub struct PositionQueryResult {
    /// Result of checking lines and openings at the position.
    pub geometry: PositionCheck,
    /// Lowest floor reached by the body radius, including the base sector.
    pub dropoff_z: f64,
    /// Linedef that supplied `dropoff_z`, if it is lower than the base floor.
    pub dropoff_line: Option<usize>,
    /// Nearest overlapping solid dynamic actor, if any.
    pub blocking_actor: Option<ActorId>,
    /// Every linedef touched by the body's horizontal radius, in index order.
    pub(crate) contacted_lines: crate::level::LineCandidates,
}

impl PositionQueryResult {
    /// Borrows touched linedef indices in level order without allocating.
    /// See the [example](query_position).
    #[must_use]
    pub fn contacted_lines(&self) -> &[usize] {
        &self.contacted_lines
    }

    /// Whether geometry and dynamic actors admit the body at this position.
    /// See the [example](query_position).
    #[must_use]
    pub const fn fits(&self) -> bool {
        self.geometry.fits() && self.blocking_actor.is_none()
    }
}

/// Checks a body against map geometry and live dynamic actor bodies without
/// changing either. `None` means the point lies outside map topology or the
/// query bounds are invalid.
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_engine::{MapPoint, PositionQueryInput, check_position, query_position};
///
/// let level = room::level()?;
/// let at = |x| PositionQueryInput::player(MapPoint { x, y: 0.0 }, 0.0);
/// let center = query_position(&level, at(0.0)).ok_or("outside")?;
/// assert!(center.fits() && center.contacted_lines().is_empty());
///
/// // The imp stands in the way here, and the closed door there.
/// let imp = query_position(&level, at(-90.0)).ok_or("outside")?;
/// assert!(imp.geometry.fits() && imp.blocking_actor.is_some() && !imp.fits());
/// let door = query_position(&level, at(120.0)).ok_or("outside")?;
/// assert_eq!(door.contacted_lines(), [2]);
///
/// // Lines alone, for the size of a player.
/// let lines = check_position(&level, MapPoint { x: 120.0, y: 0.0 }).ok_or("outside")?;
/// assert_eq!((lines.fits(), lines.blocking_line), (false, Some(2)));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn query_position(
    level: &RuntimeLevel,
    input: PositionQueryInput,
) -> Option<PositionQueryResult> {
    if !input.position.is_finite()
        || !input.feet_z.is_finite()
        || !input.radius.is_finite()
        || input.radius < 0.0
        || !input.height.is_finite()
        || input.height < 0.0
    {
        return None;
    }
    let (min, max) = input.position.box_around(input.radius);
    let candidates = level.line_candidates(min, max);
    let mut contacted_lines = crate::level::LineCandidates::default();
    let geometry = check_lines(
        level,
        input.position,
        Body { radius: input.radius, height: input.height },
        candidates.into_iter(),
        |index| contacted_lines.push(index),
    )?;
    let (dropoff_z, dropoff_line) =
        dropoff(level, geometry.sector, &contacted_lines)?;
    Some(PositionQueryResult {
        geometry,
        dropoff_z,
        dropoff_line,
        blocking_actor: blocking_actor(level, input),
        contacted_lines,
    })
}

/// The lowest floor beside any of `lines`, and the line that has it, or the
/// floor of `sector` and no line when none is lower.
fn dropoff(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
    lines: &[usize],
) -> Option<(f64, Option<usize>)> {
    let mut dropoff_z = level.sector(sector)?.floor_height;
    let mut dropoff_line = None;
    for &index in lines {
        let line = level.line(index)?;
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
    Some((dropoff_z, dropoff_line))
}

/// The nearest solid actor whose body overlaps the queried body; equally
/// near ones resolve to the lowest id.
fn blocking_actor(
    level: &RuntimeLevel,
    input: PositionQueryInput,
) -> Option<ActorId> {
    let vertical_top = input.feet_z + input.height;
    let any_height = infinitely_tall(level, input.missile);
    level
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
        .map(|(_, id)| id)
}

/// Checks collision without changing the level or player. `None` means the
/// destination is outside topology. See the [example](query_position).
#[must_use]
pub fn check_position(
    level: &RuntimeLevel,
    position: MapPoint,
) -> Option<PositionCheck> {
    if !position.is_finite() {
        return None;
    }
    let (min, max) = position.box_around(PLAYER_RADIUS);
    let candidates = level.line_candidates(min, max);
    check_lines(level, position, PLAYER_BODY, candidates.into_iter(), |_| {})
}

/// The floor and ceiling of the sector at `position` alone, as a body
/// that passes through walls takes them. Source: `MF_NOCLIP` in
/// `P_CheckPosition`.
pub(super) fn sector_position(
    level: &RuntimeLevel,
    position: MapPoint,
) -> Option<PositionCheck> {
    if !position.is_finite() {
        return None;
    }
    check_lines(level, position, PLAYER_BODY, std::iter::empty(), |_| {})
}

/// The size of a body whose position is checked.
#[derive(Clone, Copy)]
struct Body {
    radius: f64,
    height: f64,
}

const PLAYER_BODY: Body = Body { radius: PLAYER_RADIUS, height: PLAYER_HEIGHT };

/// Combines the sector at `position` with each of `lines` that `body`
/// touches there. `touched` sees every touched line, in order.
fn check_lines(
    level: &RuntimeLevel,
    position: MapPoint,
    body: Body,
    lines: impl Iterator<Item = usize>,
    mut touched: impl FnMut(usize),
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
        if distance >= body.radius - CONTACT_TOLERANCE {
            continue;
        }
        touched(index);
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
                (ceiling - floor < body.height)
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
    let Opening { floor, ceiling } = front.opening_with(back);
    Ok((floor, ceiling))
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
    let (min, max) = position.box_around(radius);
    let candidates = level.thing_candidates(min, max);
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
