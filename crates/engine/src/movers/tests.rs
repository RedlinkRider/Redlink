use redlink_definitions::actors::BossDeathEffect;
use redlink_resources::MapNodeChild;

use super::*;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::level::{MapPoint, PLAYER_HEIGHT, RuntimeActorSpawn};
use crate::player::{PlayerBody, PlayerCommand};
use crate::specials::{
    DoorAction, KeyColor, KeyItem, LineAction, LineSpecial, SectorSpecial,
};

mod ceilings;
mod doors;
mod floors;
mod monsters;
mod saved;

pub(crate) type Line = (MapPoint, MapPoint, Option<usize>, Option<usize>, u32);

pub(crate) const DOOR: usize = 0;
pub(crate) const ROOM_A: usize = 1;
pub(crate) const ROOM_B: usize = 2;
pub(crate) const WEST_DOOR_LINE: usize = 0;
pub(crate) const EAST_DOOR_LINE: usize = 1;
pub(crate) const DOOR_OPEN_HEIGHT: f64 = 92.0;

pub(crate) fn p(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

/// Room A (x < 0, ceiling 128) and room B (x > 16, ceiling 96) joined by a
/// 16-unit door sector whose lines face outward into the rooms.
pub(crate) fn corridor(
    door_ceiling: f64,
    start: MapPoint,
    extra: &[Line],
) -> RuntimeLevel {
    let mut lines = vec![
        (p(0., 32.), p(0., -32.), Some(ROOM_A), Some(DOOR), 0),
        (p(16., -32.), p(16., 32.), Some(ROOM_B), Some(DOOR), 0),
        (p(16., -32.), p(0., -32.), Some(DOOR), None, 0),
        (p(0., 32.), p(16., 32.), Some(DOOR), None, 0),
        (p(-128., -32.), p(-128., 32.), Some(ROOM_A), None, 0),
        (p(0., -32.), p(-128., -32.), Some(ROOM_A), None, 0),
        (p(-128., 32.), p(0., 32.), Some(ROOM_A), None, 0),
        (p(144., -32.), p(16., -32.), Some(ROOM_B), None, 0),
        (p(16., 32.), p(144., 32.), Some(ROOM_B), None, 0),
        (p(144., 32.), p(144., -32.), Some(ROOM_B), None, 0),
    ];
    lines.extend_from_slice(extra);
    let north = p(0., 1.);
    let mut level = RuntimeLevel::test_level_with_bsp(
        &[(0., door_ceiling), (0., 128.), (0., 96.)],
        &lines,
        &[
            (
                p(0., 0.),
                north,
                MapNodeChild::Subsector(1),
                MapNodeChild::Subsector(0),
            ),
            (
                p(16., 0.),
                north,
                MapNodeChild::Subsector(2),
                MapNodeChild::Node(0),
            ),
        ],
        &[ROOM_A, DOOR, ROOM_B],
        start,
    );
    level.set_test_line_special(WEST_DOOR_LINE, 1);
    level.set_test_line_special(EAST_DOOR_LINE, 1);
    level
}

/// A body standing at `position` facing `angle` degrees in `level`'s geometry.
pub(crate) fn body_at(
    door_ceiling: f64,
    position: MapPoint,
    angle: f64,
) -> PlayerBody {
    let level = corridor(door_ceiling, position, &[]);
    let mut body = PlayerBody::spawn(&level).unwrap();
    body.run_tics(
        &level,
        PlayerCommand {
            yaw_delta_radians: angle.to_radians(),
            ..Default::default()
        },
        0,
    );
    body
}

pub(crate) fn door_ceiling(level: &RuntimeLevel) -> f64 {
    level.sectors().nth(DOOR).unwrap().ceiling_height
}

pub(crate) fn door_sector(level: &RuntimeLevel) -> RuntimeSectorId {
    level.point_sector(p(8., 0.)).unwrap()
}

pub(crate) fn run_steps(
    movers: &mut SectorMovers,
    level: &mut RuntimeLevel,
    mut body: Option<&mut PlayerBody>,
    steps: u32,
) {
    for _ in 0..steps {
        movers.tic(level, body.as_deref_mut());
    }
}

impl SectorMovers {
    /// Crosses a line as a player without keys.
    pub(crate) fn cross_line(
        &mut self,
        level: &mut RuntimeLevel,
        crossing: crate::LineCrossing,
    ) {
        let player = PlayerBody::spawn(level).unwrap();
        self.cross_line_by(level, crossing, Some(&player));
    }
}

/// Runs the tics due in a frame of `elapsed_seconds` on the movers' clock.
pub(crate) fn advance(
    movers: &mut SectorMovers,
    level: &mut RuntimeLevel,
    body: Option<&mut PlayerBody>,
    elapsed_seconds: f64,
) {
    let tics = movers.due_tics(elapsed_seconds);
    run_steps(movers, level, body, tics);
}

pub(crate) fn run_seconds(
    movers: &mut SectorMovers,
    level: &mut RuntimeLevel,
    mut body: Option<&mut PlayerBody>,
    seconds: f64,
) {
    let mut remaining = seconds;
    while remaining > 0.0 {
        let slice = remaining.min(0.25);
        advance(movers, level, body.as_deref_mut(), slice);
        remaining -= slice;
    }
}

pub(crate) const WEST_WALL: usize = 4;
pub(crate) const SWITCH_OPEN_STAY: i32 = 103;

/// A body in room A facing the west wall, which carries a switch special
/// and shows a switch texture.
pub(crate) fn facing_switch(
    level: &mut RuntimeLevel,
    special: i32,
    tag: i32,
) -> PlayerBody {
    level.set_test_line_special(WEST_WALL, special);
    level.set_test_line_tag(WEST_WALL, tag);
    level.set_test_switch_texture(WEST_WALL);
    body_at(0., p(-100., 0.), 180.)
}
