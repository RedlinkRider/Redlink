//! The arch-vile's fire attack.

use super::momentum::PLAYER_MASS;
use crate::level::{
    ActorId, ActorState, ActorTarget, MapPoint, RuntimeActor,
    RuntimeActorSpawn, RuntimeLevel, SightBody,
};
use redlink_definitions::actors::{ActorClass, StateLabel};
use redlink_definitions::{SoundEffect, StateArguments};

/// The sound of a corpse that an arch-vile raises.
const RAISE_SOUND: SoundEffect = SoundEffect::Monster("DSSLOP");
/// How far in front of its victim the fire burns.
const FIRE_DISTANCE: f64 = 24.0;
/// Damage of the arch-vile's attack before its fire explodes.
const VILE_DAMAGE: u16 = 20;
/// Upward momentum the attack gives its victim, times the victim's mass.
const VILE_LAUNCH: f64 = 1000.0;
/// Splash damage of the fire's explosion.
const FIRE_DAMAGE: u16 = 70;

impl RuntimeLevel {
    /// `VileChase`: a moving arch-vile first raises a corpse its front
    /// reaches and then heals, as classic `A_VileChase` does; otherwise it
    /// chases.
    pub(super) fn vile_chase(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) {
        if self.raise_corpse(id, Some(RAISE_SOUND), player) {
            self.enter_label(id, StateLabel::Heal, player);
        } else {
            self.chase(id, player);
        }
    }

    /// `HealChase`: [`Self::vile_chase`] with the sound and the state to enter
    /// from the `arguments` of its own state. Source: the MBF21 specification.
    pub(super) fn heal_chase(
        &mut self,
        id: ActorId,
        arguments: StateArguments,
        player: Option<SightBody>,
    ) {
        let sound = self.numbered_sound(arguments.get(1).unwrap_or(0));
        if self.raise_corpse(id, sound, player) {
            let state = arguments.get(0).unwrap_or(0);
            self.enter_number(id, state, player);
        } else {
            self.chase(id, player);
        }
    }

    /// Raises a corpse in front of actor `id` onto its side, with `sound`.
    /// Whether there was one.
    fn raise_corpse(
        &mut self,
        id: ActorId,
        sound: Option<SoundEffect>,
        player: Option<SightBody>,
    ) -> bool {
        let Some(corpse) = self.raisable_corpse(id, player) else {
            return false;
        };
        self.raise(corpse, sound, player);
        let friend = self.is_friend(id);
        self.set_friend(corpse, friend);
        true
    }

    /// The first corpse within reach of the point an arch-vile's stride
    /// lands on that can rise where it lies.
    fn raisable_corpse(
        &self,
        id: ActorId,
        player: Option<SightBody>,
    ) -> Option<ActorId> {
        let vile = self.actor(id)?;
        let (step_x, step_y) = vile.move_direction?.step();
        let fast = self.fast_monsters();
        let stride = vile.state.map_or(0.0, |state| {
            f64::from(state.definition().walking_speed(fast))
        });
        let front = MapPoint {
            x: vile.position().x + step_x * stride,
            y: vile.position().y + step_y * stride,
        };
        let vile_radius = vile.radius();
        self.actors()
            .find(|corpse| {
                corpse.id() != id
                    && self.is_raisable_corpse(corpse, front, vile_radius)
                    && self.revives_in_place(corpse, player)
            })
            .map(RuntimeActor::id)
    }

    /// Whether `corpse` is a finished corpse of a class that rises, within
    /// reach of `front`.
    fn is_raisable_corpse(
        &self,
        corpse: &RuntimeActor,
        front: MapPoint,
        vile_radius: f64,
    ) -> bool {
        let Some(state) = corpse.state else { return false };
        let definition = state.definition();
        let reach = definition.radius + vile_radius;
        state.has(StateLabel::Raise)
            && !corpse.is_alive()
            && state.tics() == -1
            && (front.x - corpse.position().x).abs() <= reach
            && (front.y - corpse.position().y).abs() <= reach
    }

    /// Whether `corpse` fits at its spot with its raised size.
    fn revives_in_place(
        &self,
        corpse: &RuntimeActor,
        player: Option<SightBody>,
    ) -> bool {
        let Some((radius, height)) = self.raised_size(corpse) else {
            return false;
        };
        let living = corpse.resized(radius, height);
        self.spot_is_clear(living, corpse.position(), corpse.feet_z, player)
    }

    /// The radius and height `corpse` rises with. The original only undoes
    /// the death's quartering of the height, so a crushed corpse, which has
    /// no size, rises as a ghost monster; Boom restores the class's size.
    fn raised_size(&self, corpse: &RuntimeActor) -> Option<(f64, f64)> {
        let definition = corpse.state?.definition();
        // QUIRK: as in `A_VileChase`. Switched by the level's ghost monsters
        // setting, and off under Boom rules.
        let ghosts = self.ghost_monsters()
            && self.profile().crushed_corpses_rise_as_ghosts();
        Some(if ghosts {
            (corpse.radius(), corpse.height * 4.0)
        } else {
            (definition.radius, definition.height)
        })
    }

    /// Stands a corpse up at its spot with full health and its raise
    /// states, as classic `A_VileChase` does.
    fn raise(
        &mut self,
        corpse: ActorId,
        sound: Option<SoundEffect>,
        player: Option<SightBody>,
    ) {
        let Some((state, (radius, height))) = self
            .actor(corpse)
            .and_then(|actor| actor.state.zip(self.raised_size(actor)))
        else {
            return;
        };
        let Some(actor) = self.actor_mut(corpse) else { return };
        actor.health = state.definition().health;
        actor.flags = state.definition().flags;
        actor.target = None;
        actor.last_enemy = None;
        self.resize_actor(corpse, radius, height);
        self.actor_sound(corpse, |_| sound);
        self.enter_label(corpse, StateLabel::Raise, player);
    }

    /// `VileTarget`: faces the target and lights a fire at it, then moves
    /// the fire as [`Self::fire`] does.
    pub(super) fn vile_target(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) {
        let Some((target, _)) = self.face_target(id, player) else { return };
        let victim = self.actor(id).and_then(|vile| vile.target);
        let definition = self.definitions().actor(ActorClass::ArchvileFire);
        let Some(state) = ActorState::enter(
            self.definitions(),
            definition.class,
            StateLabel::Spawn,
        ) else {
            return;
        };
        let spawn = RuntimeActorSpawn::of(
            definition,
            target.position,
            target.feet_z,
            false,
        );
        let Ok(fire) = self.add_actor(spawn, false, None, 0) else {
            return;
        };
        if let Some(actor) = self.actor_mut(fire) {
            actor.begin(state);
            actor.shooter = Some(ActorTarget::Actor(id));
            actor.target = victim;
        }
        if let Some(vile) = self.actor_mut(id) {
            vile.fire = Some(fire);
        }
        self.fire(fire, player);
    }

    /// `Fire`, `StartFire` and `FireCrackle`: while the arch-vile that lit
    /// it sees its victim, the fire burns 24 units in front of where the
    /// victim faces, at its feet.
    pub(super) fn fire(&mut self, id: ActorId, player: Option<SightBody>) {
        let Some(fire) = self.actor(id) else { return };
        let Some(ActorTarget::Actor(vile)) = fire.shooter else { return };
        let Some(vile) = self.actor(vile) else {
            return;
        };
        let Some(victim) = self.target_body(id, player) else { return };
        if !self.check_sight(vile.sight_body(), victim) {
            return;
        }
        let facing = match fire.target {
            Some(ActorTarget::Actor(other)) => self
                .actor(other)
                .map_or(0.0, |other| f64::from(other.angle_degrees)),
            _ => self.player_angle_degrees(),
        };
        let ahead = victim.position.ahead(facing, FIRE_DISTANCE);
        self.set_actor_pose(id, ahead, victim.feet_z);
    }

    /// `VileAttack`: faces the target and, if in sight, hurts it for 20 and
    /// throws it upward at 1000 over its mass units per tic. The fire then
    /// moves between the two and explodes for 70 splash damage.
    pub(super) fn vile_attack(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) {
        let Some((target, angle)) = self.face_target(id, player) else {
            return;
        };
        let Some(vile) = self.actor(id) else { return };
        if !self.check_sight(vile.sight_body(), target) {
            return;
        }
        let (victim, fire, inflictor, attacker) =
            (vile.target, vile.fire, vile.sight_body(), vile.position());
        self.actor_sound(id, |_| Some(SoundEffect::Explosion));
        if let Some(ActorTarget::Actor(victim)) = victim {
            self.damage_by_actor(victim, VILE_DAMAGE, id, player);
            if let Some(actor) = self.actor_mut(victim) {
                let mass = actor
                    .state
                    .map_or(PLAYER_MASS, |state| state.definition().mass);
                actor.momentum[2] = VILE_LAUNCH / f64::from(mass.max(1));
            }
        } else {
            self.queue_player_hit(
                VILE_DAMAGE,
                Some(VILE_LAUNCH / f64::from(PLAYER_MASS)),
                inflictor,
                attacker,
            );
        }
        let Some((fire, feet_z)) = fire
            .and_then(|fire| self.actor(fire))
            .map(|fire| (fire.id(), fire.feet_z))
        else {
            return;
        };
        let between = target.position.ahead(angle, -FIRE_DISTANCE);
        self.set_actor_pose(fire, between, feet_z);
        self.radius_attack(fire, FIRE_DAMAGE, player);
    }
}

#[cfg(test)]
mod tests;
