//! Wind, currents and points that push or pull the bodies near them.
//!
//! The lines numbered 224 to 226 set them up at the start of the level, and
//! each works while the type of its sector has Boom's pusher bit. Source:
//! Boom's `P_SpawnPushers` and `T_Pusher`, with MBF's `PIT_PushThing`; only
//! the facts are used.

use serde::{Deserialize, Serialize};

use crate::clock::{self, SimulationRate};
use crate::level::{
    ActorId, MapPoint, PULL_POINT, PUSH_POINT, PositionQueryInput,
    RestoreError, RuntimeLevel, RuntimeLine, RuntimeSectorId, SightBody,
    approx_distance,
};
use crate::player::PlayerBody;
use crate::reached::SectorsReached;
use crate::scroll::stands_by_weight;
use crate::specials::{LineAction, PushAction};

/// Momentum per tic for each unit of a line's length. Source: `PUSH_FACTOR`.
const PUSH_PER_LENGTH: f64 = 1.0 / 128.0;
/// What a point's push, times the square of the distance, is for each unit of
/// its line's length. Source: `PIT_PushThing` in MBF.
const POINT_STRENGTH: f64 = 128.0;
/// Height of such a thing, to see it by.
const POINT_HEIGHT: f64 = 8.0;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
enum Force {
    /// Full in the air and half on the floor or wading in deep water.
    Wind([f64; 2]),
    /// On the floor and in deep water alone.
    Current([f64; 2]),
    Point {
        source: MapPoint,
        /// The length of the line, half the distance the force reaches.
        magnitude: f64,
        pulls: bool,
    },
}

/// One force, and the sector whose type switches it on.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
struct Pusher {
    sector: RuntimeSectorId,
    force: Force,
}

/// Everything that pushes bodies in one level.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct Pushers {
    pushers: Vec<Pusher>,
}

impl Pushers {
    /// Starts the pushers of every line that has one.
    pub(crate) fn new(level: &RuntimeLevel) -> Self {
        let mut pushers = Vec::new();
        for line in level.lines() {
            let LineAction::Push(action) = line.special.action else {
                continue;
            };
            for sector in level.sectors_with_tag(line.tag) {
                let force = force(level, line, action, sector);
                pushers.extend(force.map(|force| Pusher { sector, force }));
            }
        }
        Self { pushers }
    }

    /// Checks that `level` has every sector these saved pushers use.
    pub(crate) fn check_restored(
        &self,
        level: &RuntimeLevel,
    ) -> Result<(), RestoreError> {
        self.pushers
            .iter()
            .try_for_each(|pusher| level.check_sector(pusher.sector))
    }

    /// Pushes every body in reach by one fixed step.
    pub(crate) fn step(
        &self,
        level: &mut RuntimeLevel,
        mut player: Option<&mut PlayerBody>,
        rate: SimulationRate,
    ) {
        let tics = rate.step_seconds() / clock::tics(1);
        let mut reached = SectorsReached::default();
        for pusher in &self.pushers {
            if level
                .sector(pusher.sector)
                .is_some_and(|sector| sector.special.pushers)
            {
                let player = player.as_deref_mut();
                pusher.push(level, player, tics, &mut reached);
            }
        }
    }
}

/// The force `line` sets up in `sector`. A point needs a thing there; of
/// several, the last counts. Source: `P_GetPushThing`.
fn force(
    level: &RuntimeLevel,
    line: &RuntimeLine,
    action: PushAction,
    sector: RuntimeSectorId,
) -> Option<Force> {
    let along = [line.end.x - line.start.x, line.end.y - line.start.y];
    let push = along.map(|length| length * PUSH_PER_LENGTH);
    Some(match action {
        PushAction::Wind => Force::Wind(push),
        PushAction::Current => Force::Current(push),
        PushAction::Point => {
            let point = level
                .things()
                .filter(|thing| {
                    level.thing_spawned(thing.id)
                        && thing.sector == sector
                        && [PUSH_POINT, PULL_POINT].contains(&thing.type_id)
                })
                .last()?;
            Force::Point {
                source: point.position,
                magnitude: approx_distance(along[0], along[1]),
                pulls: point.type_id == PULL_POINT,
            }
        }
    })
}

impl Pusher {
    /// Adds the push of `tics` tics to every body it works on: those of the
    /// player in its sector for wind and currents, and whatever can be shot
    /// around a point.
    fn push(
        self,
        level: &mut RuntimeLevel,
        player: Option<&mut PlayerBody>,
        tics: f64,
        reached: &mut SectorsReached,
    ) {
        // Voodoo dolls see with the player's eyes.
        let eye_z = player.as_deref().map(PlayerBody::view_z);
        if let Some(player) =
            player.filter(|player| !player.inventory().no_clipping())
            && let Some([x, y]) = self.push_on_player(level, player, reached)
        {
            player.thrust([x * tics, y * tics]);
        }
        for (id, [x, y]) in self.pushes_on_actors(level, eye_z, reached) {
            if let Some(actor) = level.actor_mut(id) {
                actor.momentum[0] += x * tics;
                actor.momentum[1] += y * tics;
                actor.carried = true;
            }
        }
    }

    fn push_on_player(
        self,
        level: &RuntimeLevel,
        player: &PlayerBody,
        reached: &mut SectorsReached,
    ) -> Option<[f64; 2]> {
        if matches!(self.force, Force::Point { .. }) {
            return player
                .is_alive()
                .then(|| self.point_push(level, player.sight_body()))?;
        }
        let body =
            PositionQueryInput::player(player.position(), player.feet_z());
        let floor_z = reached.floor_in(level, self.sector, None, body)?;
        let feet_z = body.feet_z;
        self.steady_push(level, feet_z, floor_z, Some(player.view_z()))
    }

    fn pushes_on_actors(
        self,
        level: &RuntimeLevel,
        eye_z: Option<f64>,
        reached: &mut SectorsReached,
    ) -> Vec<(ActorId, [f64; 2])> {
        if let Force::Point { source, magnitude, .. } = self.force {
            return level
                .actors_near(source, 2.0 * magnitude)
                .filter(|actor| actor.is_shootable() && !actor.flags().no_clip)
                .filter_map(|actor| {
                    let push = self.point_push(level, actor.sight_body())?;
                    Some((actor.id(), push))
                })
                .collect();
        }
        level
            .actors_near_sector(self.sector)
            .filter(|actor| actor.is_voodoo_doll() && stands_by_weight(actor))
            .filter_map(|actor| {
                let body = actor.body_at(actor.position());
                let id = actor.id();
                let floor_z =
                    reached.floor_in(level, self.sector, Some(id), body)?;
                let feet_z = body.feet_z;
                let push = self.steady_push(level, feet_z, floor_z, eye_z)?;
                Some((id, push))
            })
            .collect()
    }

    /// Wind and currents for a body with its feet at `feet_z` in the sector,
    /// where `floor_z` is the highest floor it can stand on. No wind blows on
    /// a player whose eye is under water. Source: `T_Pusher`.
    fn steady_push(
        self,
        level: &RuntimeLevel,
        feet_z: f64,
        floor_z: f64,
        eye_z: Option<f64>,
    ) -> Option<[f64; 2]> {
        let surface =
            level.water_control(self.sector).map(|water| water.floor_height);
        match self.force {
            Force::Wind(push) => {
                let floor = match surface {
                    Some(surface) if eye_z.is_some_and(|eye| eye < surface) => {
                        return None;
                    }
                    Some(surface) => surface,
                    None => floor_z,
                };
                let share = if feet_z > floor { 1.0 } else { 0.5 };
                Some(push.map(|axis| axis * share))
            }
            Force::Current(push) => {
                let floor = match surface {
                    Some(surface) => surface,
                    None => level.sector(self.sector)?.floor_height,
                };
                (feet_z <= floor).then_some(push)
            }
            Force::Point { .. } => None,
        }
    }

    /// The push of a point on `body`, if it is in reach and sees the point:
    /// it weakens with the square of the distance. A body exactly on the
    /// point has no direction to go and stays. Source: MBF's `PIT_PushThing`.
    fn point_push(
        self,
        level: &RuntimeLevel,
        body: SightBody,
    ) -> Option<[f64; 2]> {
        let Force::Point { source, magnitude, pulls } = self.force else {
            return None;
        };
        let [x, y] = [body.position.x - source.x, body.position.y - source.y];
        if approx_distance(x, y) >= 2.0 * magnitude {
            return None;
        }
        let point = SightBody {
            position: source,
            feet_z: level.sector(self.sector)?.floor_height,
            height: POINT_HEIGHT,
        };
        if !level.check_sight(body, point) {
            return None;
        }
        let distance = x.hypot(y);
        if distance == 0.0 {
            return None;
        }
        let away = if pulls { -1.0 } else { 1.0 };
        let speed = magnitude * POINT_STRENGTH / (distance * distance + 1.0);
        let share = away * speed / distance;
        Some([x * share, y * share])
    }
}

#[cfg(test)]
mod tests;
