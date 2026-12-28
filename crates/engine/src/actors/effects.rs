//! Bullet puffs and blood.

use super::attack::{ShotPath, ShotStop, WallHit};
use crate::level::{
    ActorId, ActorState, MapPoint, RuntimeActor, RuntimeActorSpawn,
    RuntimeLevel,
};
use redlink_definitions::StateId;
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
    /// at `wall`, starting at `state` or else its spawn state. A bullet that flies into the
    /// sky, or hits a wall between two sky ceilings, leaves none.
    pub(super) fn spawn_wall_puff(
        &mut self,
        path: ShotPath,
        wall: WallHit,
        state: Option<StateId>,
    ) {
        let (position, z) = path.point_before(wall.fraction, PUFF_BEFORE_WALL);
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
                        || back.is_some_and(|back| self.swallows_shots(back, z))
                    {
                        return;
                    }
                }
            }
            ShotStop::Floor | ShotStop::Ceiling { sky: false } => {}
        }
        let puff = ActorClass::BulletPuff;
        let id = self.spawn_effect(puff, position, z, state, PUFF_RISE);
        if let Some(puff) = id.and_then(|id| self.actor_mut(id)) {
            puff.shot_sector = wall.sector;
        }
    }

    /// What a bullet of `damage` leaves on the actor it hit at `fraction`:
    /// blood, or a bullet puff in `puff_state` on one that does not
    /// bleed. Source: `PTR_ShootTraverse`.
    pub(super) fn spawn_hit_effect(
        &mut self,
        victim: ActorId,
        path: ShotPath,
        fraction: f64,
        damage: u16,
        puff_state: Option<StateId>,
    ) {
        if self.actor(victim).is_none_or(RuntimeActor::bleeds) {
            self.spawn_blood(path, fraction, damage);
            return;
        }
        let (position, z) = path.point_before(fraction, BLOOD_BEFORE_BODY);
        let puff = ActorClass::BulletPuff;
        self.spawn_effect(puff, position, z, puff_state, PUFF_RISE);
    }

    /// Classic `P_SpawnBlood` before the actor a bullet hit at `fraction`.
    /// Smaller hits start later in the sequence: at the second state for 9
    /// to 12 damage and at the third below 9.
    pub(super) fn spawn_blood(
        &mut self,
        path: ShotPath,
        fraction: f64,
        damage: u16,
    ) {
        let (position, z) = path.point_before(fraction, BLOOD_BEFORE_BODY);
        let state = match damage {
            9..=12 => Some(StateId::LESS_BLOOD),
            0..9 => Some(StateId::LEAST_BLOOD),
            _ => None,
        };
        self.spawn_effect(ActorClass::Blood, position, z, state, BLOOD_RISE);
    }

    /// The blood a missile draws where it rips through a body.
    pub(super) fn spawn_rip_blood(&mut self, position: MapPoint, z: f64) {
        self.spawn_effect(ActorClass::Blood, position, z, None, BLOOD_RISE);
    }

    /// The blood a crusher draws at `position` and `z`, flying off in a
    /// random direction. Source: `PIT_ChangeSector`.
    pub(crate) fn spawn_crush_blood(&mut self, position: MapPoint, z: f64) {
        let blood =
            self.spawn_rising(ActorClass::Blood, position, z, None, 0.0, 0);
        let mut speed = || self.random_mut().difference() / 16.0;
        let momentum = [speed(), speed(), 0.0];
        if let Some(blood) = blood.and_then(|id| self.actor_mut(id)) {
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
        self.spawn_effect(ActorClass::BulletPuff, position, z, None, PUFF_RISE);
        let behind =
            MapPoint { x: position.x - step[0], y: position.y - step[1] };
        let smoke = ActorClass::RevenantTracerSmoke;
        self.spawn_rising(smoke, behind, z, None, SMOKE_RISE, 3);
    }

    /// Spawns a puff or blood at `z`, offset by up to 4 units either way,
    /// as [`Self::spawn_rising`] does.
    fn spawn_effect(
        &mut self,
        class: ActorClass,
        position: MapPoint,
        z: f64,
        state: Option<StateId>,
        rise: f64,
    ) -> Option<ActorId> {
        let feet_z = z + self.random_mut().difference() / 64.0;
        self.spawn_rising(class, position, feet_z, state, rise, 3)
    }

    /// Spawns an effect at `feet_z` in `state`, or else its spawn state,
    /// rising at `rise` units per tic, with its first state
    /// shortened by a random amount masked by `shorten`.
    pub(super) fn spawn_rising(
        &mut self,
        class: ActorClass,
        position: MapPoint,
        feet_z: f64,
        state: Option<StateId>,
        rise: f64,
        shorten: u8,
    ) -> Option<ActorId> {
        let definition = self.definitions().actor(class);
        let mut state = match state {
            Some(state) => ActorState::at(self.definitions(), class, state)?,
            None => {
                ActorState::enter(self.definitions(), class, StateLabel::Spawn)?
            }
        };
        let spawn = RuntimeActorSpawn::of(definition, position, feet_z, false);
        let id = self.add_actor(spawn, false, None, 0).ok()?;
        if shorten != 0 {
            state.shorten_tics(self.random_mut().byte() & shorten);
        }
        if let Some(effect) = self.actor_mut(id) {
            effect.begin(state);
            effect.momentum = [0.0, 0.0, rise];
        }
        Some(id)
    }
}

#[cfg(test)]
mod tests;
