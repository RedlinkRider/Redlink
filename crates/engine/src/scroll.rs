//! Walls, floors and ceilings whose texture scrolls, and floors that carry
//! what stands on them.
//!
//! The lines that scroll do so from the start of the level, without a
//! trigger. Source: Boom's `P_SpawnScrollers` and `T_Scroll`; only the facts
//! are used.

use serde::{Deserialize, Serialize};

use crate::clock::{self, SimulationRate};
use crate::level::{
    PLAYER_HEIGHT, PLAYER_RADIUS, PositionQueryInput, RestoreError,
    RuntimeActor, RuntimeLevel, RuntimeLine, RuntimeSectorId,
};
use crate::player::PlayerBody;
use crate::reached::SectorsReached;
use crate::specials::{LineAction, ScrollAction, ScrollDrive, ScrollEffect};

/// Speed per tic for each unit of a line's length. Source: `SCROLL_SHIFT`.
const SPEED_PER_LENGTH: f64 = 1.0 / 32.0;
/// Texels per tic for each texel of a side's offsets on MBF21's lines.
const SPEED_PER_OFFSET: f64 = 1.0 / 8.0;
/// Momentum a floor adds per tic for each unit it scrolls. Against the
/// friction of a floor it carries as fast as the floor scrolls. Source:
/// `CARRYFACTOR`.
const CARRY_FACTOR: f64 = 0.09375;

/// Something whose texture scrolls. See the [example](crate::SectorMovers).
#[derive(
    Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize,
)]
pub enum ScrolledSurface {
    /// The walls of a sidedef, by its index in the map.
    Side(usize),
    /// The floor of a sector.
    Floor(RuntimeSectorId),
    /// The ceiling of a sector.
    Ceiling(RuntimeSectorId),
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
enum Target {
    Surface(ScrolledSurface),
    /// What stands on the floor of a sector.
    Bodies(RuntimeSectorId),
}

/// The sector whose changes of height set a scroller's speed.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
struct Control {
    sector: RuntimeSectorId,
    /// Its floor and ceiling heights added up, as the scroller last saw them.
    last_height: f64,
}

impl Control {
    fn new(level: &RuntimeLevel, sector: RuntimeSectorId) -> Option<Self> {
        Some(Self { sector, last_height: height_sum(level, sector)? })
    }

    /// How far the floor and ceiling moved since the last call, added up.
    fn change(&mut self, level: &RuntimeLevel) -> f64 {
        let Some(height) = height_sum(level, self.sector) else { return 0.0 };
        height - std::mem::replace(&mut self.last_height, height)
    }
}

fn height_sum(level: &RuntimeLevel, sector: RuntimeSectorId) -> Option<f64> {
    let sector = level.sector(sector)?;
    Some(sector.floor_height + sector.ceiling_height)
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
enum Drive {
    Constant,
    /// Scrolls by the speed for each unit the control sector moves.
    Displacement(Control),
    /// Each unit the control sector moves changes how fast it scrolls.
    Accelerative {
        control: Control,
        velocity: [f64; 2],
    },
}

/// One scrolling surface or carrying floor.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
struct Scroller {
    target: Target,
    /// Per tic, or per unit the control sector moves.
    speed: [f64; 2],
    drive: Drive,
    /// What to add to the texture coordinates, which grow to the right and
    /// down, since the level started.
    moved: [f64; 2],
    /// The part of `moved` from the latest step. Not saved: until the next
    /// step, the texture is drawn where it is.
    #[serde(skip)]
    last_step: [f64; 2],
}

impl Scroller {
    /// What this step adds to the texture coordinates, or to a momentum.
    fn advance(&mut self, level: &RuntimeLevel, tics: f64) -> [f64; 2] {
        match &mut self.drive {
            Drive::Constant => scaled(self.speed, tics),
            Drive::Displacement(control) => {
                scaled(self.speed, control.change(level))
            }
            Drive::Accelerative { control, velocity } => {
                *velocity =
                    sum(*velocity, scaled(self.speed, control.change(level)));
                scaled(*velocity, tics)
            }
        }
    }
}

fn scaled([x, y]: [f64; 2], factor: f64) -> [f64; 2] {
    [x * factor, y * factor]
}

fn sum([x, y]: [f64; 2], [more_x, more_y]: [f64; 2]) -> [f64; 2] {
    [x + more_x, y + more_y]
}

/// Everything that scrolls in one level.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct Scrollers {
    scrollers: Vec<Scroller>,
}

impl Scrollers {
    /// Starts the scrollers of every line that has one.
    pub(crate) fn new(level: &RuntimeLevel) -> Self {
        let mut scrollers = Vec::new();
        for (index, line) in level.lines().enumerate() {
            let LineAction::Scroll(action) = line.special.action else {
                continue;
            };
            start(level, index, line, action, &mut scrollers);
        }
        Self { scrollers }
    }

    /// Checks that `level` has every sector these saved scrollers use.
    pub(crate) fn check_restored(
        &self,
        level: &RuntimeLevel,
    ) -> Result<(), RestoreError> {
        for scroller in &self.scrollers {
            match scroller.target {
                Target::Surface(
                    ScrolledSurface::Floor(sector)
                    | ScrolledSurface::Ceiling(sector),
                )
                | Target::Bodies(sector) => level.check_sector(sector)?,
                Target::Surface(ScrolledSurface::Side(_)) => {}
            }
            match scroller.drive {
                Drive::Constant => {}
                Drive::Displacement(control)
                | Drive::Accelerative { control, .. } => {
                    level.check_sector(control.sector)?;
                }
            }
        }
        Ok(())
    }

    /// Scrolls every surface by one fixed step and pushes what stands on the
    /// floors that carry.
    pub(crate) fn step(
        &mut self,
        level: &mut RuntimeLevel,
        mut player: Option<&mut PlayerBody>,
        rate: SimulationRate,
    ) {
        let tics = rate.step_seconds() / clock::tics(1);
        let mut reached = SectorsReached::default();
        for scroller in &mut self.scrollers {
            let step = scroller.advance(level, tics);
            match scroller.target {
                Target::Surface(_) => {
                    scroller.moved = sum(scroller.moved, step);
                    scroller.last_step = step;
                }
                Target::Bodies(_) if step == [0.0; 2] => {}
                Target::Bodies(sector) => {
                    let player = player.as_deref_mut();
                    carry(level, player, sector, step, &mut reached);
                }
            }
        }
    }

    /// Every scrolled surface with its offset, `alpha` of the way through the
    /// latest step. A surface that several lines scroll comes several times,
    /// and its offsets add up.
    pub(crate) fn offsets(
        &self,
        alpha: f64,
    ) -> impl Iterator<Item = (ScrolledSurface, [f64; 2])> + '_ {
        self.scrollers.iter().filter_map(move |scroller| {
            let Target::Surface(surface) = scroller.target else {
                return None;
            };
            let rest = scaled(scroller.last_step, alpha - 1.0);
            Some((surface, sum(scroller.moved, rest)))
        })
    }
}

/// Adds the scrollers `action` starts for `line`, the level's line `index`.
fn start(
    level: &RuntimeLevel,
    index: usize,
    line: &RuntimeLine,
    action: ScrollAction,
    scrollers: &mut Vec<Scroller>,
) {
    let mut add = |target, speed, drive| {
        scrollers.push(Scroller {
            target,
            speed,
            drive,
            moved: [0.0; 2],
            last_step: [0.0; 2],
        });
    };
    let side = |line: &RuntimeLine| {
        let side = ScrolledSurface::Side(line.front_sidedef?);
        Some(Target::Surface(side))
    };
    let back = |line: &RuntimeLine| {
        let side = ScrolledSurface::Side(line.back_sidedef?);
        Some(Target::Surface(side))
    };
    let along = [line.end.x - line.start.x, line.end.y - line.start.y];
    let speed @ [x, y] = scaled(along, SPEED_PER_LENGTH);
    let by_offsets = {
        let [x, y] = line.front_offsets.map(f64::from);
        [-x, y]
    };
    let drive = match action {
        ScrollAction::Wall { texels_per_tic, both_sides } => {
            let speed = [f64::from(texels_per_tic), 0.0];
            if let Some(side) = side(line) {
                add(side, speed, Drive::Constant);
            }
            if let Some(side) = back(line).filter(|_| both_sides) {
                add(side, seen_from_behind(speed), Drive::Constant);
            }
            return;
        }
        ScrollAction::WallByOffsets => {
            if let Some(side) = side(line) {
                add(side, by_offsets, Drive::Constant);
            }
            return;
        }
        ScrollAction::TaggedWallsByOffsets { drive, .. }
        | ScrollAction::Tagged { drive, .. } => drive,
    };
    let control = || Control::new(level, line.front?);
    let drive = match drive {
        ScrollDrive::Constant => Some(Drive::Constant),
        ScrollDrive::Displacement => control().map(Drive::Displacement),
        ScrollDrive::Accelerative => control()
            .map(|control| Drive::Accelerative { control, velocity: [0.0; 2] }),
    };
    let Some(drive) = drive else { return };
    let sectors = || level.sectors_with_tag(line.tag);
    let other_walls = || {
        level.lines().enumerate().filter_map(|(other, wall)| {
            (other != index && wall.tag == line.tag)
                .then(|| Some((side(wall)?, wall)))
                .flatten()
        })
    };
    match action {
        ScrollAction::Wall { .. } | ScrollAction::WallByOffsets => {}
        ScrollAction::TaggedWallsByOffsets { both_sides, .. } => {
            let speed = scaled(by_offsets, SPEED_PER_OFFSET);
            for (side, wall) in other_walls() {
                add(side, speed, drive);
                if let Some(side) = back(wall).filter(|_| both_sides) {
                    add(side, seen_from_behind(speed), drive);
                }
            }
        }
        ScrollAction::Tagged { effect: ScrollEffect::Ceiling, .. } => {
            for sector in sectors() {
                let ceiling = ScrolledSurface::Ceiling(sector);
                add(Target::Surface(ceiling), [-x, y], drive);
            }
        }
        ScrollAction::Tagged {
            effect: ScrollEffect::Floor { scrolls, carries },
            ..
        } => {
            for sector in sectors().filter(|_| scrolls) {
                let floor = ScrolledSurface::Floor(sector);
                add(Target::Surface(floor), [-x, y], drive);
            }
            for sector in sectors().filter(|_| carries) {
                let push = scaled(speed, CARRY_FACTOR);
                add(Target::Bodies(sector), push, drive);
            }
        }
        ScrollAction::Tagged { effect: ScrollEffect::Walls, .. } => {
            for (side, wall) in other_walls() {
                add(side, turned_to_wall(speed, wall), drive);
            }
        }
    }
}

/// The scrolling of a line's back side that goes the same way across the map as
/// `speed` does on its front.
const fn seen_from_behind([x, y]: [f64; 2]) -> [f64; 2] {
    [-x, y]
}

/// The scrolling of `wall` for a `speed` across the map: what runs along the
/// wall moves its texture sideways, and what runs into it moves it up or
/// down. Source: `Add_WallScroller`.
fn turned_to_wall([x, y]: [f64; 2], wall: &RuntimeLine) -> [f64; 2] {
    let along = [wall.end.x - wall.start.x, wall.end.y - wall.start.y];
    let length = along[0].hypot(along[1]);
    [
        -(x * along[0] + y * along[1]) / length,
        (y * along[0] - x * along[1]) / length,
    ]
}

/// Adds `push` to the momentum of every body on the floor of `sector` or in
/// its deep water, even one that only reaches into it. Water carries what
/// flies, too. Source: `sc_carry` in `T_Scroll`.
fn carry(
    level: &mut RuntimeLevel,
    player: Option<&mut PlayerBody>,
    sector: RuntimeSectorId,
    push: [f64; 2],
    reached: &mut SectorsReached,
) {
    let Some(floor) = level.sector(sector).map(|sector| sector.floor_height)
    else {
        return;
    };
    let surface = level.water_control(sector).map(|water| water.floor_height);
    let in_water = |feet_z| {
        surface.is_some_and(|surface| surface > floor && feet_z < surface)
    };
    if let Some(player) = player.filter(|player| {
        !player.inventory().no_clipping()
            && (player.feet_z() <= floor || in_water(player.feet_z()))
            && reached
                .floor_in(level, sector, None, player_query(player))
                .is_some()
    }) {
        player.thrust(push);
    }
    let carried: Vec<_> = level
        .actors_near_sector(sector)
        .filter(|actor| {
            let feet_z = actor.feet_z();
            (feet_z <= floor && stands_by_weight(actor)
                || in_water(feet_z) && !actor.flags().no_clip)
                && reached
                    .floor_in(
                        level,
                        sector,
                        Some(actor.id()),
                        actor.body_at(actor.position()),
                    )
                    .is_some()
        })
        .map(RuntimeActor::id)
        .collect();
    for id in carried {
        if let Some(actor) = level.actor_mut(id) {
            actor.momentum[0] += push[0];
            actor.momentum[1] += push[1];
            actor.carried = true;
        }
    }
}

/// Whether a floor holds the actor up, unlike a flying or passing one.
pub(crate) fn stands_by_weight(actor: &RuntimeActor) -> bool {
    let flags = actor.flags();
    !flags.no_gravity && !flags.no_clip
}

fn player_query(player: &PlayerBody) -> PositionQueryInput {
    PositionQueryInput {
        position: player.position(),
        feet_z: player.feet_z(),
        radius: PLAYER_RADIUS,
        height: PLAYER_HEIGHT,
        ignore_actor: None,
        missile: false,
    }
}

#[cfg(test)]
mod tests;
