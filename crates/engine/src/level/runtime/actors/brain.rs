//! The boss brain's death: the explosions that fill its room and the exit
//! that ends the level.

use super::super::{MapPoint, RuntimeLevel, SightBody, SkillLevel};
use super::{
    ActorId, ActorState, ActorTarget, RuntimeActor, RuntimeActorSpawn,
};
use redlink_definitions::actors::{ActorClass, BossDeathEffect, StateLabel};

/// Tics per frame of a spawn shot. Source: `S_SPAWN1` to `S_SPAWN4`.
const SHOT_FRAME_TICS: f64 = 3.0;

/// How far behind the brain the first explosion of a scream starts.
const SCREAM_BEHIND: f64 = 196.0;
/// How far in front of the brain a scream's explosions reach.
const SCREAM_AHEAD: f64 = 320.0;
/// How far apart a scream's explosions are spaced across the room.
const SCREAM_SPACING: f64 = 8.0;
/// How far in front of the brain a scream's explosions start.
const SCREAM_DEPTH: f64 = 320.0;
/// Height above the floor where a brain explosion starts.
const EXPLOSION_HEIGHT: f64 = 128.0;
/// Sideways spread of an explosion per unit of random difference, which is
/// 2048 fixed-point units.
const EXPLOSION_SPREAD: f64 = 32.0;
/// Rise per tic of a brain explosion, from its random momentum.
const EXPLOSION_RISE_DIVISOR: f64 = 128.0;

impl RuntimeLevel {
    /// `BrainScream`: fills the room in front of the brain with explosions.
    pub(super) fn brain_scream(&mut self, id: ActorId) {
        let Some(brain) = self.actors.get(id).map(|actor| actor.position)
        else {
            return;
        };
        let mut x = brain.x - SCREAM_BEHIND;
        while x < brain.x + SCREAM_AHEAD {
            let position = MapPoint { x, y: brain.y - SCREAM_DEPTH };
            self.spawn_brain_explosion(position);
            x += SCREAM_SPACING;
        }
    }

    /// `BrainExplode`: starts the next explosion beside the one that calls
    /// it, so the explosions go on until the level ends.
    pub(super) fn brain_explode(&mut self, id: ActorId) {
        let Some(position) = self.actors.get(id).map(|actor| actor.position)
        else {
            return;
        };
        let first = f64::from(self.random.byte());
        let second = f64::from(self.random.byte());
        let x = position.x + (first - second) / EXPLOSION_SPREAD;
        self.spawn_brain_explosion(MapPoint { x, y: position.y });
    }

    /// `BrainAwake`: collects the boss targets, in actor order, for the spit
    /// cycle.
    pub(super) fn brain_awake(&mut self) {
        self.brain_targets = self
            .actors
            .iter()
            .filter(|actor| is_class(actor, ActorClass::BossTarget))
            .map(RuntimeActor::id)
            .collect();
        self.brain_target_next = 0;
    }

    /// `BrainSpit`: fires a spawn shot from the eye `id` at the next boss
    /// target. On Easy and Baby skill only every other spit fires.
    pub(super) fn brain_spit(&mut self, id: ActorId) {
        self.brain_spit_toggle = !self.brain_spit_toggle;
        let easy = matches!(self.skill, SkillLevel::Baby | SkillLevel::Easy);
        let count = self.brain_targets.len();
        if count == 0 || easy && !self.brain_spit_toggle {
            return;
        }
        let Some(&target_id) = self.brain_targets.get(self.brain_target_next)
        else {
            return;
        };
        self.brain_target_next = (self.brain_target_next + 1) % count;
        let (Some(eye), Some(target)) = (
            self.actors.get(id).map(RuntimeActor::position),
            self.actors.get(target_id).map(RuntimeActor::sight_body),
        ) else {
            return;
        };
        let Some(shot) = self.spawn_missile(id, ActorClass::SpawnShot, target)
        else {
            return;
        };
        let Some(actor) = self.actors.get_mut(shot) else { return };
        let frames = (target.position.y - eye.y) / actor.momentum[1];
        let tics = (frames.trunc() / SHOT_FRAME_TICS).trunc();
        actor.target = Some(ActorTarget::Actor(target_id));
        actor.reaction_time = tics.clamp(0.0, f64::from(u8::MAX)) as u8;
    }

    /// `SpawnFly`: counts a spawn shot down to its target, then sets a
    /// teleport fog and a random monster there and removes the shot.
    pub(super) fn spawn_fly(&mut self, id: ActorId, player: Option<SightBody>) {
        let Some(shot) = self.actors.get_mut(id) else { return };
        shot.reaction_time = shot.reaction_time.saturating_sub(1);
        if shot.reaction_time != 0 {
            return;
        }
        let Some(ActorTarget::Actor(target)) = shot.target else { return };
        _ = self.actors.remove(id);
        let Some((position, feet_z)) = self
            .actors
            .get(target)
            .map(|actor| (actor.position(), actor.feet_z()))
        else {
            return;
        };
        self.spawn_rising(ActorClass::SpawnFire, position, feet_z, 0, 0.0, 0);
        let class = spawned_monster(self.random.byte());
        self.spawn_monster_at(class, position, feet_z, player);
    }

    /// Spawns `class` standing at `feet_z`, awake at once if it sees the
    /// player, as `A_SpawnFly` does.
    fn spawn_monster_at(
        &mut self,
        class: ActorClass,
        position: MapPoint,
        feet_z: f64,
        player: Option<SightBody>,
    ) {
        let definition = class.definition();
        let spawn = RuntimeActorSpawn {
            position,
            feet_z,
            radius: f64::from(definition.radius),
            height: f64::from(definition.height),
            health: definition.health,
            solid: true,
        };
        let Ok(id) = self.spawn_actor(spawn) else { return };
        self.monster_stomps(id, position, spawn.radius, player);
        let state = ActorState::enter(definition, StateLabel::Spawn, 0)
            .map(|state| state.with_fast_monsters(self.fast_monsters()));
        if let Some(actor) = self.actors.get_mut(id) {
            actor.state = state;
            actor.reaction_time = definition.reaction_time;
        }
        if self.look_for_player(id, player, true) {
            self.enter_label(id, StateLabel::See, player);
        }
    }

    /// `BrainDie`: ends the level.
    pub(super) fn brain_die(&mut self) {
        self.boss_death_effects.push(BossDeathEffect::ExitLevel);
    }

    fn spawn_brain_explosion(&mut self, position: MapPoint) {
        let feet_z = EXPLOSION_HEIGHT + 2.0 * f64::from(self.random.byte());
        let rise = f64::from(self.random.byte()) / EXPLOSION_RISE_DIVISOR;
        self.spawn_rising(
            ActorClass::BrainExplosion,
            position,
            feet_z,
            0,
            rise,
            7,
        );
    }
}

/// Whether `actor` is in a state of `class`.
pub(super) fn is_class(actor: &RuntimeActor, class: ActorClass) -> bool {
    actor.state().is_some_and(|state| state.definition().class == class)
}

/// The monster a spawn shot brings, from the roll of a random byte. Source:
/// the distribution in `A_SpawnFly`.
fn spawned_monster(roll: u8) -> ActorClass {
    match roll {
        0..50 => ActorClass::DoomImp,
        50..90 => ActorClass::Demon,
        90..120 => ActorClass::Spectre,
        120..130 => ActorClass::PainElemental,
        130..160 => ActorClass::Cacodemon,
        160..162 => ActorClass::Archvile,
        162..172 => ActorClass::Revenant,
        172..192 => ActorClass::Arachnotron,
        192..222 => ActorClass::Fatso,
        222..246 => ActorClass::HellKnight,
        246.. => ActorClass::BaronOfHell,
    }
}

#[cfg(test)]
mod tests;
