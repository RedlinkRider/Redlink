//! Bullet puffs and blood.

use super::super::{MapPoint, RuntimeLevel};
use super::attack::{ShotStop, WallHit};
use super::{ActorId, ActorState, RuntimeActor, RuntimeActorSpawn};
use crate::player::ActorTracePoint;
use redlink_definitions::actors::{ActorClass, StateLabel};

/// How far before the wall a bullet puff appears. Source: `4*FRACUNIT` in
/// `PTR_ShootTraverse`.
const PUFF_BEFORE_WALL: f64 = 4.0;
/// How far before the actor hit blood or a puff appears. Source: `10*FRACUNIT` in
/// `PTR_ShootTraverse`.
const BLOOD_BEFORE_BODY: f64 = 10.0;
/// Rise per tic of a new bullet puff.
const PUFF_RISE: f64 = 1.0;
/// Rise per tic of new blood, before gravity slows it.
const BLOOD_RISE: f64 = 2.0;
/// Rise per tic of a tracer's smoke.
const SMOKE_RISE: f64 = 1.0;

impl RuntimeLevel {
    /// Classic `P_SpawnPuff` where a bullet from `start` toward `end` stops
    /// at `wall`, starting at state `index`. A bullet that flies into the
    /// sky, or hits a wall between two sky ceilings, leaves none.
    pub(super) fn spawn_wall_puff(
        &mut self,
        start: ActorTracePoint,
        end: ActorTracePoint,
        wall: WallHit,
        index: u8,
    ) {
        let (position, z) = trace_point(
            start,
            end,
            wall.fraction - PUFF_BEFORE_WALL / trace_length(start, end),
        );
        match wall.stop {
            ShotStop::Ceiling { sky: true } => return,
            ShotStop::Wall(line) => {
                let Some(line) = self.line(line) else { return };
                let (front, back) = (line.front, line.back);
                if let Some(front) =
                    front.filter(|&front| self.has_sky_ceiling(front))
                {
                    let above_sky = self
                        .sector(front)
                        .is_some_and(|sector| z > sector.ceiling_height);
                    if above_sky
                        || back.is_some_and(|back| self.has_sky_ceiling(back))
                    {
                        return;
                    }
                }
            }
            ShotStop::Floor | ShotStop::Ceiling { sky: false } => {}
        }
        let puff = ActorClass::BulletPuff;
        let id = self.spawn_effect(puff, position, z, index, PUFF_RISE);
        if let Some(puff) = id.and_then(|id| self.actors.get_mut(id)) {
            puff.shot_sector = wall.sector;
        }
    }

    /// What a bullet of `damage` leaves on the actor it hit at `fraction`:
    /// blood, or a bullet puff from state `puff_index` on one that does not
    /// bleed. Source: `PTR_ShootTraverse`.
    pub(super) fn spawn_hit_effect(
        &mut self,
        victim: ActorId,
        start: ActorTracePoint,
        end: ActorTracePoint,
        fraction: f64,
        damage: u16,
        puff_index: u8,
    ) {
        if self.actor(victim).is_none_or(RuntimeActor::bleeds) {
            self.spawn_blood(start, end, fraction, damage);
            return;
        }
        let before = fraction - BLOOD_BEFORE_BODY / trace_length(start, end);
        let (position, z) = trace_point(start, end, before);
        let puff = ActorClass::BulletPuff;
        self.spawn_effect(puff, position, z, puff_index, PUFF_RISE);
    }

    /// Classic `P_SpawnBlood` before the actor a bullet hit at `fraction`.
    /// Smaller hits start later in the sequence: at the second state for 9
    /// to 12 damage and at the third below 9.
    pub(super) fn spawn_blood(
        &mut self,
        start: ActorTracePoint,
        end: ActorTracePoint,
        fraction: f64,
        damage: u16,
    ) {
        let (position, z) = trace_point(
            start,
            end,
            fraction - BLOOD_BEFORE_BODY / trace_length(start, end),
        );
        let index = match damage {
            9..=12 => 1,
            0..9 => 2,
            _ => 0,
        };
        self.spawn_effect(ActorClass::Blood, position, z, index, BLOOD_RISE);
    }

    /// The blood a crusher draws at `position` and `z`, flying off in a
    /// random direction. Source: `PIT_ChangeSector`.
    pub(crate) fn spawn_crush_blood(&mut self, position: MapPoint, z: f64) {
        let blood =
            self.spawn_rising(ActorClass::Blood, position, z, 0, 0.0, 0);
        let mut speed = || {
            let first = f64::from(self.random.byte());
            let second = f64::from(self.random.byte());
            (first - second) / 16.0
        };
        let momentum = [speed(), speed(), 0.0];
        if let Some(blood) = blood.and_then(|id| self.actors.get_mut(id)) {
            blood.momentum = momentum;
        }
    }

    /// The trail a tracer at `position` and `z` leaves: a bullet puff where
    /// it is and smoke one `step` behind.
    pub(super) fn spawn_tracer_trail(
        &mut self,
        position: MapPoint,
        z: f64,
        step: [f64; 2],
    ) {
        self.spawn_effect(ActorClass::BulletPuff, position, z, 0, PUFF_RISE);
        let behind =
            MapPoint { x: position.x - step[0], y: position.y - step[1] };
        let smoke = ActorClass::RevenantTracerSmoke;
        self.spawn_rising(smoke, behind, z, 0, SMOKE_RISE, 3);
    }

    /// Spawns a puff or blood at `z`, offset by up to 4 units either way,
    /// as [`Self::spawn_rising`] does.
    fn spawn_effect(
        &mut self,
        class: ActorClass,
        position: MapPoint,
        z: f64,
        index: u8,
        rise: f64,
    ) -> Option<ActorId> {
        let first = f64::from(self.random.byte());
        let second = f64::from(self.random.byte());
        let feet_z = z + (first - second) / 64.0;
        self.spawn_rising(class, position, feet_z, index, rise, 3)
    }

    /// Spawns an effect at `feet_z` from state `index` of its `Spawn`
    /// sequence, rising at `rise` units per tic, with its first state
    /// shortened by a random amount masked by `shorten`.
    pub(super) fn spawn_rising(
        &mut self,
        class: ActorClass,
        position: MapPoint,
        feet_z: f64,
        index: u8,
        rise: f64,
        shorten: u8,
    ) -> Option<ActorId> {
        let definition = class.definition();
        let mut state =
            ActorState::enter(definition, StateLabel::Spawn, index)?;
        let spawn = RuntimeActorSpawn {
            position,
            feet_z,
            radius: f64::from(definition.radius),
            height: f64::from(definition.height),
            health: definition.health,
            solid: false,
        };
        let id = self.actors.spawn(spawn, false, None, None, 0).ok()?;
        if shorten != 0 {
            state.shorten_tics(self.random.byte() & shorten);
        }
        if let Some(effect) = self.actors.get_mut(id) {
            effect.state = Some(state);
            effect.momentum = [0.0, 0.0, rise];
        }
        Some(id)
    }
}

/// Horizontal length of a bullet's path.
fn trace_length(start: ActorTracePoint, end: ActorTracePoint) -> f64 {
    (end.position.x - start.position.x).hypot(end.position.y - start.position.y)
}

/// The point at `fraction` along a bullet's path, and its height.
fn trace_point(
    start: ActorTracePoint,
    end: ActorTracePoint,
    fraction: f64,
) -> (MapPoint, f64) {
    let lerp = |from: f64, to: f64| from + (to - from) * fraction;
    (
        MapPoint {
            x: lerp(start.position.x, end.position.x),
            y: lerp(start.position.y, end.position.y),
        },
        lerp(start.z, end.z),
    )
}

#[cfg(test)]
mod tests;
