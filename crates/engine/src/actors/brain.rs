//! The boss brain's death: the explosions that fill its room and the exit
//! that ends the level.

use crate::level::{
    ActorId, ActorState, ActorTarget, MapPoint, RuntimeActor,
    RuntimeActorSpawn, RuntimeLevel, SightBody, SkillLevel, SoundOrigin,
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
        let Some(brain) = self.actor(id).map(|actor| actor.position()) else {
            return;
        };
        self.emit_centered_sound(redlink_definitions::SoundEffect::Monster(
            "DSBOSDTH",
        ));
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
        let Some(position) = self.actor(id).map(|actor| actor.position())
        else {
            return;
        };
        let x = position.x + self.random_mut().difference() / EXPLOSION_SPREAD;
        self.spawn_brain_explosion(MapPoint { x, y: position.y });
    }

    /// `BrainAwake`: collects the boss targets, in actor order, for the spit
    /// cycle.
    pub(super) fn brain_awake(&mut self) {
        let targets = self
            .actors()
            .filter(|actor| is_class(actor, ActorClass::BossTarget))
            .map(RuntimeActor::id)
            .collect();
        let brain = self.boss_brain_mut();
        brain.targets = targets;
        brain.next = 0;
        self.emit_centered_sound(redlink_definitions::SoundEffect::Monster(
            "DSBOSSIT",
        ));
    }

    /// `BrainSpit`: fires a spawn shot from the eye `id` at the next boss
    /// target. On Easy and Baby skill only every other spit fires.
    pub(super) fn brain_spit(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) {
        let easy = matches!(self.skill(), SkillLevel::Baby | SkillLevel::Easy);
        let brain = self.boss_brain_mut();
        brain.spit_toggle = !brain.spit_toggle;
        let count = brain.targets.len();
        if count == 0 || easy && !brain.spit_toggle {
            return;
        }
        let Some(&target_id) = brain.targets.get(brain.next) else {
            return;
        };
        brain.next = (brain.next + 1) % count;
        let (Some(eye), Some(target)) = (
            self.actor(id).map(RuntimeActor::position),
            self.actor(target_id).map(RuntimeActor::sight_body),
        ) else {
            return;
        };
        let Some(shot) =
            self.spawn_missile(id, ActorClass::SpawnShot, target, player)
        else {
            return;
        };
        self.emit_centered_sound(redlink_definitions::SoundEffect::Monster(
            "DSBOSPIT",
        ));
        let friend = self.is_friend(id);
        self.set_friend(shot, friend);
        let Some(actor) = self.actor_mut(shot) else { return };
        let frames = (target.position.y - eye.y) / actor.momentum[1];
        let tics = (frames.trunc() / SHOT_FRAME_TICS).trunc();
        actor.target = Some(ActorTarget::Actor(target_id));
        actor.reaction_time = tics.max(0.0) as i32;
    }

    /// `SpawnFly`: when the countdown ends, remove the shot before
    /// spawning teleport fog, with its sound, and a random monster at its
    /// target.
    pub(super) fn spawn_fly(&mut self, id: ActorId, player: Option<SightBody>) {
        let Some(shot) = self.actor_mut(id) else { return };
        shot.reaction_time = (shot.reaction_time - 1).max(0);
        if shot.reaction_time != 0 {
            return;
        }
        let Some(ActorTarget::Actor(target)) = shot.target else { return };
        let friend = shot.flags().friend;
        _ = self.remove_actor(id);
        let Some((position, feet_z)) =
            self.actor(target).map(|actor| (actor.position(), actor.feet_z()))
        else {
            return;
        };
        let fog = self.spawn_rising(
            ActorClass::SpawnFire,
            position,
            feet_z,
            None,
            0.0,
            0,
        );
        let origin = fog.map_or(SoundOrigin::Anonymous, SoundOrigin::Actor);
        self.emit_positioned_sound(
            origin,
            redlink_definitions::SoundEffect::Teleport,
            position,
        );
        let class = spawned_monster(self.random_mut().byte());
        self.spawn_monster_at(class, friend, (position, feet_z), player);
    }

    /// Spawns `class` standing at `feet_z`, awake at once if it sees a target,
    /// as `A_SpawnFly` does.
    fn spawn_monster_at(
        &mut self,
        class: ActorClass,
        friend: bool,
        (position, feet_z): (MapPoint, f64),
        player: Option<SightBody>,
    ) {
        let definition = self.definitions().actor(class);
        let spawn = RuntimeActorSpawn::of(definition, position, feet_z, true);
        let Ok(id) = self.spawn_actor(spawn) else { return };
        self.stomps(id, position, spawn.radius, player, true);
        let state =
            ActorState::enter(self.definitions(), class, StateLabel::Spawn)
                .map(|state| state.with_fast_monsters(self.fast_monsters()));
        if let Some(actor) = self.actor_mut(id) {
            if let Some(state) = state {
                actor.begin(state);
            }
            actor.reaction_time = definition.reaction_time;
        }
        self.set_friend(id, friend);
        if self.look_for_target(id, player, true) {
            self.enter_label(id, StateLabel::See, player);
        }
    }

    /// `BrainDie`: ends the level.
    pub(super) fn brain_die(&mut self) {
        self.queue_boss_death_effect(BossDeathEffect::ExitLevel);
    }

    fn spawn_brain_explosion(&mut self, position: MapPoint) {
        let feet_z =
            EXPLOSION_HEIGHT + 2.0 * f64::from(self.random_mut().byte());
        let rise = f64::from(self.random_mut().byte()) / EXPLOSION_RISE_DIVISOR;
        self.spawn_rising(
            ActorClass::BrainExplosion,
            position,
            feet_z,
            None,
            rise,
            7,
        );
    }
}

/// Whether `actor` is in a state of `class`.
pub(super) fn is_class(actor: &RuntimeActor, class: ActorClass) -> bool {
    actor.state().is_some_and(|state| state.class() == class)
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
