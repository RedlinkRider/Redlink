//! Player-body movement and collision against a runtime map.

use crate::map::{MapPoint, RuntimeLevel, RuntimeLine, RuntimeSectorId};

/// Radius of the classic player collision cylinder.
pub const PLAYER_RADIUS: f64 = 16.0;
/// Height of the classic player collision cylinder.
pub const PLAYER_HEIGHT: f64 = 56.0;
/// Standing eye height above the player's feet, below the top of the body
/// so the view stays clear of a ceiling the body only just fits under.
pub const PLAYER_EYE_HEIGHT: f64 = 41.0;
/// Highest ledge the player can walk up.
pub const MAX_STEP_HEIGHT: f64 = 24.0;

const BLOCKING_LINE: u32 = 0x0001;
const GRAVITY: f64 = 800.0;
const MAX_SUBSTEP_DISTANCE: f64 = 8.0;
const MAX_SUBSTEPS: u32 = 128;
/// Margin by which a line may overlap the nominal radius without touching.
///
/// Classic Doom treats a body resting exactly flush against a line as not
/// touching it, which keeps passages exactly as wide as the body usable.
/// Floating-point positions are never exactly flush, so the same passages
/// need a small explicit margin.
const CONTACT_TOLERANCE: f64 = 1.0 / 64.0;
/// Constraints one displacement substep may slide along before stopping.
const MAX_SLIDE_PASSES: usize = 4;
/// Maximum event-response interval; this is numerical integration, not a simulation tick.
const MAX_COMMAND_SEGMENT_SECONDS: f64 = 0.001;
const MAX_ELAPSED_SECONDS: f64 = 0.25;
const PLAYER_ACCELERATION: f64 = 1_800.0;
/// Grounded damping; full-strength thrust reaches MAX_SPEED asymptotically.
const GROUND_DAMPING: f64 = PLAYER_ACCELERATION / MAX_SPEED;
const MAX_SPEED: f64 = 400.0;

/// A two-dimensional simulation vector in Doom map coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerVector {
    pub x: f64,
    pub y: f64,
}

impl PlayerVector {
    const ZERO: Self = Self { x: 0.0, y: 0.0 };
    fn add(self, other: Self) -> Self {
        Self { x: self.x + other.x, y: self.y + other.y }
    }
    fn scale(self, scalar: f64) -> Self {
        Self { x: self.x * scalar, y: self.y * scalar }
    }
    fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y
    }
    fn length(self) -> f64 {
        self.dot(self).sqrt()
    }
    fn finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
    fn clamp_length(self, maximum: f64) -> Self {
        let length = self.length();
        if length > maximum { self.scale(maximum / length) } else { self }
    }
}

/// Intent sampled by the platform layer for one elapsed-time update.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerCommand {
    pub forward: f64,
    pub strafe: f64,
    pub yaw_delta_radians: f64,
}

/// A physically simulated player body. Coordinates are Doom map coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerBody {
    position: MapPoint,
    feet_z: f64,
    velocity: PlayerVector,
    vertical_velocity: f64,
    yaw_radians: f64,
    grounded: bool,
}

impl PlayerBody {
    /// Applies player intent and advances collision simulation by elapsed seconds.
    pub fn update(
        &mut self,
        level: &RuntimeLevel,
        command: PlayerCommand,
        elapsed_seconds: f64,
    ) {
        if !elapsed_seconds.is_finite()
            || !command.forward.is_finite()
            || !command.strafe.is_finite()
            || !command.yaw_delta_radians.is_finite()
            || !self.is_finite()
        {
            return;
        }
        let elapsed = elapsed_seconds.clamp(0.0, MAX_ELAPSED_SECONDS);
        if elapsed == 0.0 {
            self.yaw_radians += command.yaw_delta_radians;
            return;
        }
        let mut remaining = elapsed;
        while remaining > 0.0 {
            let segment = remaining.min(MAX_COMMAND_SEGMENT_SECONDS);
            self.update_segment(
                level,
                command,
                segment,
                command.yaw_delta_radians * (segment / elapsed),
            );
            remaining -= segment;
        }
    }

    fn update_segment(
        &mut self,
        level: &RuntimeLevel,
        command: PlayerCommand,
        elapsed: f64,
        yaw_delta: f64,
    ) {
        self.yaw_radians += yaw_delta;
        let forward = PlayerVector {
            x: self.yaw_radians.cos(),
            y: self.yaw_radians.sin(),
        };
        // Map coordinates are counter-clockwise positive, so the body's
        // right-hand side is its forward direction rotated clockwise.
        let right = PlayerVector { x: forward.y, y: -forward.x };
        let intent = forward
            .scale(command.forward.clamp(-1.0, 1.0))
            .add(right.scale(command.strafe.clamp(-1.0, 1.0)))
            .clamp_length(1.0);
        let initial_velocity = self.velocity;
        let displacement = if self.grounded {
            let terminal = intent.scale(MAX_SPEED);
            let decay = (-GROUND_DAMPING * elapsed).exp();
            let difference = initial_velocity.add(terminal.scale(-1.0));
            self.velocity = terminal.add(difference.scale(decay));
            terminal
                .scale(elapsed)
                .add(difference.scale((1.0 - decay) / GROUND_DAMPING))
        } else {
            // Airborne commands do not change horizontal momentum.
            initial_velocity.scale(elapsed)
        };
        self.advance_displacement(level, elapsed, displacement);
    }

    /// Builds a player at the level's player-one start.
    pub fn spawn(level: &RuntimeLevel) -> Result<Self, PlayerSpawnError> {
        let start = level.player_one_start();
        let sector = level
            .point_sector(start.position)
            .map_err(|_| PlayerSpawnError::OutsideLevel)?;
        let bounds =
            level.sector(sector).ok_or(PlayerSpawnError::OutsideLevel)?;
        let feet_z = bounds.floor_height + start.height;
        let body = Self {
            position: start.position,
            feet_z,
            velocity: PlayerVector::ZERO,
            vertical_velocity: 0.0,
            yaw_radians: f64::from(start.angle_degrees).to_radians(),
            grounded: true,
        };
        let check = check_position(level, start.position)
            .ok_or(PlayerSpawnError::OutsideLevel)?;
        if check.fits()
            && check.floor_z <= feet_z
            && check.ceiling_z - feet_z >= PLAYER_HEIGHT
        {
            Ok(body)
        } else {
            Err(PlayerSpawnError::InsufficientClearance)
        }
    }

    #[must_use]
    pub fn eye_position(self) -> (MapPoint, f64) {
        (self.position, self.feet_z + PLAYER_EYE_HEIGHT)
    }
    #[must_use]
    pub const fn position(self) -> MapPoint {
        self.position
    }
    #[must_use]
    pub const fn feet_z(self) -> f64 {
        self.feet_z
    }
    #[must_use]
    pub const fn yaw_radians(self) -> f64 {
        self.yaw_radians
    }
    #[must_use]
    pub const fn grounded(self) -> bool {
        self.grounded
    }

    /// Advances the body by elapsed seconds. Long frames use bounded collision substeps.
    pub fn advance(&mut self, level: &RuntimeLevel, elapsed_seconds: f64) {
        if !elapsed_seconds.is_finite()
            || elapsed_seconds <= 0.0
            || !self.is_finite()
        {
            return;
        }
        let elapsed = elapsed_seconds.min(MAX_ELAPSED_SECONDS);
        self.advance_displacement(level, elapsed, self.velocity.scale(elapsed));
    }

    fn advance_displacement(
        &mut self,
        level: &RuntimeLevel,
        elapsed: f64,
        horizontal_displacement: PlayerVector,
    ) {
        let horizontal_displacement = horizontal_displacement
            .clamp_length(MAX_SUBSTEP_DISTANCE * f64::from(MAX_SUBSTEPS));
        let steps = (horizontal_displacement.length() / MAX_SUBSTEP_DISTANCE)
            .ceil()
            .max(1.0) as u32;
        for _ in 0..steps {
            self.advance_step(
                level,
                elapsed / f64::from(steps),
                horizontal_displacement.scale(1.0 / f64::from(steps)),
            );
        }
    }

    fn advance_step(
        &mut self,
        level: &RuntimeLevel,
        elapsed: f64,
        horizontal_delta: PlayerVector,
    ) {
        self.move_horizontally(level, horizontal_delta);
        self.vertical_velocity -= GRAVITY * elapsed;
        let Some(bounds) = check_position(level, self.position) else { return };
        self.feet_z += self.vertical_velocity * elapsed;
        if self.feet_z <= bounds.floor_z {
            self.feet_z = bounds.floor_z;
            self.vertical_velocity = 0.0;
        }
        if self.feet_z + PLAYER_HEIGHT > bounds.ceiling_z {
            self.feet_z = bounds.ceiling_z - PLAYER_HEIGHT;
            self.vertical_velocity = self.vertical_velocity.min(0.0);
        }
        // Derived from the resolved position so every horizontal path,
        // including a slide off a ledge, agrees on support.
        self.grounded = self.feet_z <= bounds.floor_z;
    }

    /// Moves by `delta`, sliding along each constraint that rejects the
    /// remaining displacement. A fully blocked body keeps its position and
    /// loses its horizontal velocity.
    fn move_horizontally(&mut self, level: &RuntimeLevel, delta: PlayerVector) {
        let tolerance = delta.length() * 1e-9;
        let mut remaining = delta;
        let mut normals = [PlayerVector::ZERO; MAX_SLIDE_PASSES];
        for pass in 0..=MAX_SLIDE_PASSES {
            let attempted = add_point(self.position, remaining);
            let check = check_position(level, attempted);
            if let Some(check) = check.filter(|check| self.can_enter(*check)) {
                self.position = attempted;
                // Entering was limited to MAX_STEP_HEIGHT by `can_enter`.
                self.feet_z = self.feet_z.max(check.floor_z);
                return;
            }
            // Slide along the first responsible line the displacement
            // actually moves into. A rejection without such a line means
            // the body already overlaps its constraint, which sliding
            // cannot resolve.
            let Some((normal, into)) = check.and_then(|check| {
                self.constraining_lines_for(check)
                    .into_iter()
                    .flatten()
                    .filter_map(|line| self.constraint_normal(level, line))
                    .map(|normal| (normal, remaining.dot(normal)))
                    .find(|(_, into)| *into < 0.0)
            }) else {
                break;
            };
            let Some(slot) = normals.get_mut(pass) else { break };
            remaining = remaining.add(normal.scale(-into));
            *slot = normal;
            // Sliding along this constraint must not re-enter an earlier
            // one; that is a corner the body cannot leave in this direction.
            if normals
                .iter()
                .take(pass)
                .any(|earlier| remaining.dot(*earlier) < -tolerance)
            {
                break;
            }
            let velocity_into = self.velocity.dot(normal);
            if velocity_into < 0.0 {
                self.velocity = self.velocity.add(normal.scale(-velocity_into));
            }
        }
        self.velocity = PlayerVector::ZERO;
    }

    fn can_enter(self, check: PositionCheck) -> bool {
        check.fits()
            && check.ceiling_z - self.feet_z.max(check.floor_z) >= PLAYER_HEIGHT
            && check.floor_z - self.feet_z <= MAX_STEP_HEIGHT
    }

    /// Lines that may be responsible for rejecting `check`, most likely
    /// first.
    ///
    /// A floor that is too high to step onto is reported before a ceiling
    /// that is too low: the ceiling test assumes the body stands on the
    /// destination floor, which is meaningless when that floor is out of
    /// reach. Both are returned because a combined floor and ceiling can
    /// reject a destination whose individual lines are passable.
    fn constraining_lines_for(
        self,
        check: PositionCheck,
    ) -> [Option<usize>; 2] {
        if let Some(line) = check.blocking_line {
            return [Some(line), None];
        }
        if check.floor_z - self.feet_z > MAX_STEP_HEIGHT {
            return [
                check.floor_constraint_line,
                check.ceiling_constraint_line,
            ];
        }
        let destination_feet = self.feet_z.max(check.floor_z);
        if check.ceiling_z - destination_feet < PLAYER_HEIGHT {
            return [
                check.ceiling_constraint_line,
                check.floor_constraint_line,
            ];
        }
        [None, None]
    }

    /// Unit direction from a constraining line toward the body's current
    /// position.
    ///
    /// The direction comes from the nearest point of the segment, so contact
    /// with a segment end slides around that corner instead of along the
    /// segment's own direction. Because a segment is convex, displacement
    /// perpendicular to this direction never brings the body closer to the
    /// same line.
    fn constraint_normal(
        self,
        level: &RuntimeLevel,
        line_index: usize,
    ) -> Option<PlayerVector> {
        let line = level.line(line_index)?;
        let along = offset_between(line.start, line.end);
        let length = along.length();
        let amount = segment_amount(self.position, line.start, line.end);
        let nearest = add_point(line.start, along.scale(amount));
        let offset = offset_between(nearest, self.position);
        if length == 0.0 || amount <= 0.0 || amount >= 1.0 {
            let distance = offset.length();
            return (distance > 0.0).then(|| offset.scale(1.0 / distance));
        }
        // Contact inside the segment uses its exact perpendicular, so
        // sliding along an axis-aligned wall leaves the distance to that
        // wall bit-for-bit unchanged.
        let perpendicular =
            PlayerVector { x: -along.y, y: along.x }.scale(1.0 / length);
        let side = offset.dot(perpendicular);
        if side == 0.0 {
            return None;
        }
        Some(if side < 0.0 { perpendicular.scale(-1.0) } else { perpendicular })
    }

    fn is_finite(self) -> bool {
        self.position.x.is_finite()
            && self.position.y.is_finite()
            && self.feet_z.is_finite()
            && self.velocity.finite()
            && self.vertical_velocity.is_finite()
            && self.yaw_radians.is_finite()
    }
}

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
        let distance = point_segment_distance(position, line.start, line.end);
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

fn add_point(point: MapPoint, vector: PlayerVector) -> MapPoint {
    MapPoint { x: point.x + vector.x, y: point.y + vector.y }
}
fn offset_between(from: MapPoint, to: MapPoint) -> PlayerVector {
    PlayerVector { x: to.x - from.x, y: to.y - from.y }
}
/// Position of the segment point nearest to `point`, as a `0..=1` fraction.
fn segment_amount(point: MapPoint, start: MapPoint, end: MapPoint) -> f64 {
    let segment = offset_between(start, end);
    let length_squared = segment.dot(segment);
    if length_squared == 0.0 {
        return 0.0;
    }
    (offset_between(start, point).dot(segment) / length_squared).clamp(0.0, 1.0)
}
fn point_segment_distance(
    point: MapPoint,
    start: MapPoint,
    end: MapPoint,
) -> f64 {
    let amount = segment_amount(point, start, end);
    let nearest = add_point(start, offset_between(start, end).scale(amount));
    offset_between(nearest, point).length()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlayerSpawnError {
    OutsideLevel,
    InsufficientClearance,
}

#[cfg(test)]
mod tests {
    use super::*;
    type Line = (MapPoint, MapPoint, Option<usize>, Option<usize>, u32);
    fn p(x: f64, y: f64) -> MapPoint {
        MapPoint { x, y }
    }
    fn level(lines: &[Line]) -> RuntimeLevel {
        RuntimeLevel::test_level(&[(0., 128.)], lines, p(0., 0.))
    }
    fn levels(sectors: &[(f64, f64)], lines: &[Line]) -> RuntimeLevel {
        RuntimeLevel::test_level(sectors, lines, p(0., 0.))
    }
    fn wall(x: f64) -> Line {
        (p(x, -100.), p(x, 100.), Some(0), None, 0)
    }
    #[test]
    fn f64_large_coordinates_retain_collision_precision() {
        let map = RuntimeLevel::test_level(
            &[(0., 128.)],
            &[wall(1_000_000_001.)],
            p(1_000_000_000., 0.),
        );
        let check = check_position(&map, p(1_000_000_000., 0.)).unwrap();
        assert!(!check.fits());
        assert_eq!(check.blocking_line, Some(0));
    }
    #[test]
    fn one_sided_and_blocking_retain_reason() {
        let a = check_position(&level(&[wall(20.)]), p(20., 0.)).unwrap();
        assert_eq!(a.blocking_reason, Some(PositionBlockReason::OneSided));
        let line =
            (p(20., -100.), p(20., 100.), Some(0), Some(0), BLOCKING_LINE);
        assert_eq!(
            check_position(&level(&[line]), p(20., 0.))
                .unwrap()
                .blocking_reason,
            Some(PositionBlockReason::ExplicitlyBlocking)
        );
    }
    #[test]
    fn spawn_rejects_insufficient_opening() {
        let line = (p(0., -100.), p(0., 100.), Some(0), Some(1), 0);
        assert_eq!(
            PlayerBody::spawn(&levels(&[(0., 128.), (0., 55.)], &[line])),
            Err(PlayerSpawnError::InsufficientClearance)
        );
    }
    #[test]
    fn spawn_rejects_one_sided_and_explicitly_blocking_boundaries() {
        assert_eq!(
            PlayerBody::spawn(&level(&[(
                p(0., -100.),
                p(0., 100.),
                Some(0),
                None,
                0
            )])),
            Err(PlayerSpawnError::InsufficientClearance)
        );
        assert_eq!(
            PlayerBody::spawn(&level(&[(
                p(0., -100.),
                p(0., 100.),
                Some(0),
                Some(0),
                BLOCKING_LINE,
            )])),
            Err(PlayerSpawnError::InsufficientClearance)
        );
    }
    #[test]
    fn raised_floor_24_with_ceiling_under_80_rejects() {
        let line = (p(20., -100.), p(20., 100.), Some(0), Some(1), 0);
        let map = levels(&[(0., 128.), (24., 79.)], &[line]);
        let mut b = PlayerBody::spawn(&map).unwrap();
        b.velocity = PlayerVector { x: 200., y: 0. };
        b.advance(&map, 0.1);
        assert_eq!(b.position, p(0., 0.));
    }
    #[test]
    fn slide_uses_actual_blocking_line_among_nearby_lines() {
        let horizontal = (p(-100., 20.), p(100., 20.), Some(0), Some(0), 0);
        let vertical = wall(20.);
        let map = level(&[horizontal, vertical]);
        let mut b = PlayerBody::spawn(&map).unwrap();
        b.velocity = PlayerVector { x: 100., y: 100. };
        b.advance(&map, 0.1);
        assert!(
            b.position.y > 0.,
            "must slide along the vertical line that blocked the desired move"
        );
    }
    #[test]
    fn slide_uses_the_ceiling_constraint_when_floor_and_ceiling_differ() {
        let floor_constraint =
            (p(20., -100.), p(20., 100.), Some(0), Some(1), 0);
        let ceiling_constraint =
            (p(-100., 20.), p(100., 20.), Some(0), Some(2), 0);
        let map = levels(
            &[(0., 128.), (24., 128.), (0., 79.)],
            &[floor_constraint, ceiling_constraint],
        );
        let mut body = PlayerBody::spawn(&map).unwrap();
        body.velocity = PlayerVector { x: 100., y: 100. };
        body.advance(&map, 0.1);
        assert!(body.position.x > 0., "ceiling line tangent is horizontal");
        assert_eq!(body.position.y, 0.);
    }
    #[test]
    fn ledge_clears_grounded_and_friction_on_release_is_airborne() {
        let line = (p(20., -100.), p(20., 100.), Some(0), Some(1), 0);
        let map = levels(&[(0., 128.), (-64., 128.)], &[line]);
        let mut b = PlayerBody::spawn(&map).unwrap();
        b.feet_z = 64.0;
        b.velocity = PlayerVector { x: 200., y: 0. };
        b.advance(&map, 0.01);
        assert!(!b.grounded());
        let before = b.velocity.length();
        b.update(&map, PlayerCommand::default(), 0.01);
        assert!(b.velocity.length() > before * 0.9);
    }
    #[test]
    fn active_commands_handle_ledge_departures_and_landings_across_partitions()
    {
        let portal = (p(20., -100.), p(20., 100.), Some(0), Some(1), 0);
        let ledge_map = levels(&[(0., 128.), (-64., 128.)], &[portal]);
        let command = PlayerCommand { forward: 1.0, ..Default::default() };
        let ledge_run = |partitions: &[f64], repeats: usize| {
            let mut body = PlayerBody::spawn(&ledge_map).unwrap();
            body.feet_z = 64.0;
            for _ in 0..repeats {
                for &elapsed in partitions {
                    body.update(&ledge_map, command, elapsed);
                }
            }
            body
        };
        let mut at_144_partitions = [1.0 / 144.0; 15];
        at_144_partitions[14] = 1.0 / 360.0;
        let at_30 = ledge_run(&[1.0 / 30.0; 3], 1);
        let at_60 = ledge_run(&[1.0 / 60.0; 6], 1);
        let at_144 = ledge_run(&at_144_partitions, 1);
        let irregular = ledge_run(&[0.04, 0.01, 0.03, 0.02], 1);
        assert!(!at_30.grounded());
        for other in [at_60, at_144, irregular] {
            assert!((at_30.position.x - other.position.x).abs() < 1e-8);
            assert!((at_30.velocity.x - other.velocity.x).abs() < 1e-8);
            assert_eq!(at_30.grounded(), other.grounded());
        }

        let landing_map = level(&[]);
        let landing_run = |partitions: &[f64], repeats: usize| {
            let mut body = PlayerBody::spawn(&landing_map).unwrap();
            body.feet_z = 1.0;
            body.grounded = false;
            for _ in 0..repeats {
                for &elapsed in partitions {
                    body.update(&landing_map, command, elapsed);
                }
            }
            body
        };
        let landed_30 = landing_run(&[1.0 / 30.0; 30], 1);
        let landed_60 = landing_run(&[1.0 / 60.0; 60], 1);
        let landed_144 = landing_run(&[1.0 / 144.0; 144], 1);
        let landed_irregular = landing_run(&[0.071, 0.019, 0.043, 0.067], 5);
        assert!(landed_30.grounded());
        // Event response is bounded to one 1 ms command segment.
        for other in [landed_60, landed_144, landed_irregular] {
            assert!((landed_30.position.x - other.position.x).abs() < 0.5);
            assert!((landed_30.velocity.x - other.velocity.x).abs() < 1.0);
            assert_eq!(landed_30.grounded(), other.grounded());
        }
    }
    #[test]
    fn huge_speed_and_elapsed_cannot_cross_wall() {
        let map = level(&[wall(20.)]);
        let mut b = PlayerBody::spawn(&map).unwrap();
        b.velocity = PlayerVector { x: 1e12, y: 0. };
        b.advance(&map, 1e12);
        assert!(b.position.x < 20.);
    }
    #[test]
    fn update_acceleration_release_friction_speed_cap_elapsed_clamp_and_partition()
     {
        let map = level(&[]);
        let mut b = PlayerBody::spawn(&map).unwrap();
        b.update(
            &map,
            PlayerCommand { forward: 1., ..Default::default() },
            0.1,
        );
        assert!(b.velocity.x > 0.);
        for _ in 0..10 {
            b.update(
                &map,
                PlayerCommand { forward: 1., ..Default::default() },
                0.25,
            );
        }
        assert!(b.velocity.length() <= MAX_SPEED);
        let speed = b.velocity.length();
        b.update(&map, PlayerCommand::default(), 0.1);
        assert!(b.velocity.length() < speed);
        let mut long = PlayerBody::spawn(&map).unwrap();
        let mut clamped = long;
        long.update(
            &map,
            PlayerCommand { forward: 1., ..Default::default() },
            10.,
        );
        clamped.update(
            &map,
            PlayerCommand { forward: 1., ..Default::default() },
            MAX_ELAPSED_SECONDS,
        );
        assert_eq!(long, clamped);
        let mut whole = PlayerBody::spawn(&map).unwrap();
        let mut parts = whole;
        whole.velocity = PlayerVector { x: 100., y: 0. };
        parts.velocity = whole.velocity;
        whole.advance(&map, 0.1);
        for _ in 0..10 {
            parts.advance(&map, 0.01);
        }
        assert!((whole.position.x - parts.position.x).abs() < 1e-9);
    }
    #[test]
    fn command_updates_are_partition_consistent_for_held_and_released_input() {
        let map = level(&[]);
        let held = PlayerCommand {
            forward: 0.75,
            strafe: -0.25,
            ..Default::default()
        };
        let mut whole = PlayerBody::spawn(&map).unwrap();
        let mut partitioned = whole;
        whole.update(&map, held, 0.2);
        for _ in 0..20 {
            partitioned.update(&map, held, 0.01);
        }
        whole.update(&map, PlayerCommand::default(), 0.05);
        for _ in 0..5 {
            partitioned.update(&map, PlayerCommand::default(), 0.01);
        }
        let tolerance = 1e-9;
        assert!((whole.position.x - partitioned.position.x).abs() < tolerance);
        assert!((whole.position.y - partitioned.position.y).abs() < tolerance);
        assert!((whole.velocity.x - partitioned.velocity.x).abs() < tolerance);
        assert!((whole.velocity.y - partitioned.velocity.y).abs() < tolerance);
    }
    #[test]
    fn command_updates_match_30_60_144_hz_and_irregular_partitions() {
        let map = level(&[]);
        let held =
            PlayerCommand { forward: 1.0, strafe: -0.5, ..Default::default() };
        let run = |partitions: &[f64]| {
            let mut body = PlayerBody::spawn(&map).unwrap();
            for &elapsed in partitions {
                body.update(&map, held, elapsed);
            }
            for &elapsed in partitions {
                body.update(&map, PlayerCommand::default(), elapsed);
            }
            body
        };
        let at_30 = run(&[1.0 / 30.0; 15]);
        let at_60 = run(&[1.0 / 60.0; 30]);
        let at_144 = run(&[1.0 / 144.0; 72]);
        let irregular = run(&[
            0.071, 0.019, 0.043, 0.067, 0.031, 0.084, 0.052, 0.061, 0.072,
        ]);
        let tolerance = 1e-10;
        assert!(
            (at_30.velocity.length()
                - MAX_SPEED
                    * (1.0 - (-GROUND_DAMPING * 0.5).exp())
                    * (-GROUND_DAMPING * 0.5).exp())
            .abs()
                < tolerance
        );
        for other in [at_60, at_144, irregular] {
            assert!((at_30.position.x - other.position.x).abs() < tolerance);
            assert!((at_30.position.y - other.position.y).abs() < tolerance);
            assert!((at_30.velocity.x - other.velocity.x).abs() < tolerance);
            assert!((at_30.velocity.y - other.velocity.y).abs() < tolerance);
        }
    }
    #[test]
    fn saturated_steering_is_partition_independent_and_remains_speed_limited() {
        let map = level(&[]);
        let accelerate = PlayerCommand { forward: 1.0, ..Default::default() };
        let steer = PlayerCommand { strafe: 1.0, ..Default::default() };
        let run = |partitions: &[f64], repeats: usize| {
            let mut body = PlayerBody::spawn(&map).unwrap();
            for _ in 0..20 {
                body.update(&map, accelerate, 0.25);
            }
            assert!((body.velocity.length() - MAX_SPEED).abs() < 1e-7);
            for _ in 0..repeats {
                for &elapsed in partitions {
                    body.update(&map, steer, elapsed);
                }
            }
            body
        };
        let at_30 = run(&[1.0 / 30.0; 30], 1);
        let at_60 = run(&[1.0 / 60.0; 60], 1);
        let at_144 = run(&[1.0 / 144.0; 144], 1);
        let irregular = run(
            &[0.071, 0.019, 0.043, 0.067, 0.031, 0.084, 0.052, 0.061, 0.072],
            2,
        );
        let tolerance = 1e-9;
        for other in [at_60, at_144, irregular] {
            assert!((at_30.position.x - other.position.x).abs() < tolerance);
            assert!((at_30.position.y - other.position.y).abs() < tolerance);
            assert!((at_30.velocity.x - other.velocity.x).abs() < tolerance);
            assert!((at_30.velocity.y - other.velocity.y).abs() < tolerance);
        }
        // Facing east, rightward steering accelerates toward negative Y and
        // outweighs the decaying forward velocity.
        assert!(-at_30.velocity.y > at_30.velocity.x);
        assert!(at_30.velocity.length() <= MAX_SPEED + tolerance);
    }
    #[test]
    fn flush_contact_is_not_a_collision() {
        // A body resting exactly one radius from a wall fits, as in classic
        // Doom; anything measurably closer does not.
        assert!(
            check_position(&level(&[wall(16.)]), p(0., 0.)).unwrap().fits()
        );
        assert!(
            !check_position(&level(&[wall(15.9)]), p(0., 0.)).unwrap().fits()
        );
    }
    #[test]
    fn nearest_blocking_line_is_reported_with_complete_bounds() {
        let far_wall = wall(12.);
        let near_wall = (p(-100., 4.), p(100., 4.), Some(0), None, 0);
        let portal = (p(-100., -8.), p(100., -8.), Some(0), Some(1), 0);
        let map =
            levels(&[(0., 128.), (16., 96.)], &[far_wall, near_wall, portal]);
        let check = check_position(&map, p(0., 0.)).unwrap();
        assert_eq!(check.blocking_line, Some(1));
        assert_eq!(check.blocking_reason, Some(PositionBlockReason::OneSided));
        // The portal is listed after both walls and still contributes.
        assert_eq!((check.floor_z, check.ceiling_z), (16., 96.));
        assert_eq!(check.floor_constraint_line, Some(2));
        assert_eq!(check.ceiling_constraint_line, Some(2));
    }
    #[test]
    fn body_slides_around_a_wall_end_instead_of_along_the_wall() {
        // The wall ends at (20, 0). A body below and left of that corner,
        // moving up and right, must round the corner rather than stop.
        let map = level(&[(p(20., 0.), p(20., 1000.), Some(0), None, 0)]);
        let mut body = PlayerBody::spawn(&map).unwrap();
        body.position = p(0., -20.);
        body.yaw_radians = 60.0_f64.to_radians();
        let command = PlayerCommand { forward: 1.0, ..Default::default() };
        for _ in 0..60 {
            body.update(&map, command, 1.0 / 60.0);
        }
        assert!(body.position.y > 40., "stopped at {:?}", body.position);
        assert!(check_position(&map, body.position).unwrap().fits());
        assert!(body.position.x < 20., "ended at {:?}", body.position);
    }
    #[test]
    fn doorway_exactly_as_wide_as_the_body_is_passable_off_center() {
        let left_jamb = (p(-100., 0.), p(-16., 0.), Some(0), None, 0);
        let right_jamb = (p(16., 0.), p(100., 0.), Some(0), None, 0);
        let map = level(&[left_jamb, right_jamb]);
        for start_x in [-9.0, -0.5, 0.0, 3.0, 12.0] {
            let mut body = PlayerBody::spawn(&map).unwrap();
            body.position = p(start_x, -40.);
            body.yaw_radians = std::f64::consts::FRAC_PI_2;
            let command = PlayerCommand { forward: 1.0, ..Default::default() };
            for _ in 0..120 {
                body.update(&map, command, 1.0 / 60.0);
            }
            assert!(
                body.position.y > 40.,
                "start x {start_x} stopped at {:?}",
                body.position
            );
        }
    }
    #[test]
    fn unreachable_step_is_the_constraint_even_under_a_passable_low_ceiling() {
        // The body already touches a passable low-ceiling portal (north) and
        // then reaches a 160-unit step (east). It must slide north along
        // the step instead of treating the ceiling portal as the obstacle.
        let low_ceiling = (p(768., 480.), p(896., 480.), Some(0), Some(1), 0);
        let tall_step = (p(896., 480.), p(896., 448.), Some(0), Some(2), 0);
        let step_below = (p(896., 448.), p(896., 384.), Some(0), Some(2), 0);
        let map = RuntimeLevel::test_level(
            &[(-128., 128.), (-128., 0.), (32., 128.)],
            &[low_ceiling, tall_step, step_below],
            p(880.0155, 464.0154),
        );
        let mut body = PlayerBody::spawn(&map).unwrap();
        body.yaw_radians = 76.0_f64.to_radians();
        let command = PlayerCommand { forward: 1.0, ..Default::default() };
        for _ in 0..30 {
            body.update(&map, command, 1.0 / 60.0);
        }
        assert!(body.position.y > 480., "stopped at {:?}", body.position);
        assert_eq!(body.feet_z, -128.);
    }
    #[test]
    fn concave_corner_stops_the_body_without_entering_either_wall() {
        let east = wall(20.);
        let north = (p(-100., 20.), p(100., 20.), Some(0), None, 0);
        let map = level(&[east, north]);
        let mut body = PlayerBody::spawn(&map).unwrap();
        body.yaw_radians = std::f64::consts::FRAC_PI_4;
        let command = PlayerCommand { forward: 1.0, ..Default::default() };
        for _ in 0..120 {
            body.update(&map, command, 1.0 / 60.0);
            assert!(check_position(&map, body.position).unwrap().fits());
        }
        let reach = 20. - (PLAYER_RADIUS - CONTACT_TOLERANCE);
        assert!((body.position.x - reach).abs() < 0.01);
        assert!((body.position.y - reach).abs() < 0.01);
    }
    #[test]
    fn sliding_while_unsupported_clears_grounded() {
        let map = level(&[wall(20.)]);
        let mut body = PlayerBody::spawn(&map).unwrap();
        body.feet_z = 64.0;
        body.velocity = PlayerVector { x: 500., y: 100. };
        body.advance(&map, 0.01);
        assert!(body.position.y > 0., "the move must have slid");
        assert!(!body.grounded());
    }
    #[test]
    fn strafe_moves_toward_the_body_right_hand_side() {
        let map = level(&[]);
        // Facing east, the right-hand side is south (negative Y).
        let mut east = PlayerBody::spawn(&map).unwrap();
        let right = PlayerCommand { strafe: 1.0, ..Default::default() };
        east.update(&map, right, 0.25);
        assert!(east.position.y < -1.0);
        assert!(east.position.x.abs() < 1e-9);
        // Facing north, the right-hand side is east (positive X).
        let mut north = PlayerBody::spawn(&map).unwrap();
        north.yaw_radians = std::f64::consts::FRAC_PI_2;
        north.update(&map, right, 0.25);
        assert!(north.position.x > 1.0);
        let left = PlayerCommand { strafe: -1.0, ..Default::default() };
        let mut west = PlayerBody::spawn(&map).unwrap();
        west.yaw_radians = std::f64::consts::FRAC_PI_2;
        west.update(&map, left, 0.25);
        assert!(west.position.x < -1.0);
    }
    #[test]
    fn eye_stays_below_the_top_of_the_body() {
        let map = level(&[]);
        let body = PlayerBody::spawn(&map).unwrap();
        let (_, eye_z) = body.eye_position();
        assert_eq!(eye_z, body.feet_z() + 41.0);
        assert!(eye_z < body.feet_z() + PLAYER_HEIGHT);
    }
    #[test]
    fn nonfinite_command_and_body_updates_are_unchanged() {
        let map = level(&[]);
        let mut b = PlayerBody::spawn(&map).unwrap();
        let before = b;
        b.update(
            &map,
            PlayerCommand { forward: f64::NAN, ..Default::default() },
            0.1,
        );
        b.update(&map, PlayerCommand::default(), f64::INFINITY);
        assert_eq!(b, before);
    }
}
