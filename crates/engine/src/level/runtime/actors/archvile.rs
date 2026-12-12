//! The arch-vile's fire attack.

use super::super::{MapPoint, RuntimeLevel, SightBody};
use super::momentum::PLAYER_MASS;
use super::{
    ActorId, ActorState, ActorTarget, PlayerHit, RuntimeActor,
    RuntimeActorSpawn,
};
use redlink_definitions::actors::{ActorClass, StateLabel};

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
        if let Some(corpse) = self.raisable_corpse(id, player) {
            self.raise(corpse, player);
            self.enter_label(id, StateLabel::Heal, player);
            return;
        }
        self.chase(id, player);
    }

    /// The first corpse within reach of the point an arch-vile's stride
    /// lands on that can rise where it lies.
    fn raisable_corpse(
        &self,
        id: ActorId,
        player: Option<SightBody>,
    ) -> Option<ActorId> {
        let vile = self.actors.get(id)?;
        let (step_x, step_y) = vile.move_direction?.step();
        let stride =
            vile.state.map_or(0.0, |state| f64::from(state.definition().speed));
        let front = MapPoint {
            x: vile.position.x + step_x * stride,
            y: vile.position.y + step_y * stride,
        };
        let vile_radius = vile.radius;
        self.actors
            .iter()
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
        let reach = f64::from(definition.radius) + vile_radius;
        definition.states.raise.is_some()
            && !corpse.is_alive()
            && state.tics() == -1
            && (front.x - corpse.position.x).abs() <= reach
            && (front.y - corpse.position.y).abs() <= reach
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
        let living = RuntimeActor { radius, height, ..*corpse };
        self.spot_is_clear(living, corpse.position, corpse.feet_z, player)
    }

    /// The radius and height `corpse` rises with. The original only undoes
    /// the death's quartering of the height, so a crushed corpse, which has
    /// no size, rises as a ghost monster; Boom restores the class's size.
    fn raised_size(&self, corpse: &RuntimeActor) -> Option<(f64, f64)> {
        let definition = corpse.state?.definition();
        Some(if self.ghost_monsters {
            (corpse.radius, corpse.height * 4.0)
        } else {
            (f64::from(definition.radius), f64::from(definition.height))
        })
    }

    /// Stands a corpse up at its spot with full health and its raise
    /// states, as classic `A_VileChase` does.
    fn raise(&mut self, corpse: ActorId, player: Option<SightBody>) {
        let Some((state, (radius, height))) = self
            .actors
            .get(corpse)
            .and_then(|actor| actor.state.zip(self.raised_size(actor)))
        else {
            return;
        };
        let Some(actor) = self.actors.get_mut(corpse) else { return };
        actor.health = state.definition().health;
        actor.radius = radius;
        actor.height = height;
        actor.solid = true;
        actor.target = None;
        self.actors.note_radius(radius);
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
        let victim = self.actors.get(id).and_then(|vile| vile.target);
        let definition = ActorClass::ArchvileFire.definition();
        let Some(state) = ActorState::enter(definition, StateLabel::Spawn, 0)
        else {
            return;
        };
        let spawn = RuntimeActorSpawn {
            position: target.position,
            feet_z: target.feet_z,
            radius: f64::from(definition.radius),
            height: f64::from(definition.height),
            health: definition.health,
            solid: false,
        };
        let Ok(fire) = self.actors.spawn(spawn, false, None, None, 0) else {
            return;
        };
        if let Some(actor) = self.actors.get_mut(fire) {
            actor.state = Some(state);
            actor.shooter = Some(ActorTarget::Actor(id));
            actor.target = victim;
        }
        if let Some(vile) = self.actors.get_mut(id) {
            vile.fire = Some(fire);
        }
        self.fire(fire, player);
    }

    /// `Fire`, `StartFire` and `FireCrackle`: while the arch-vile that lit
    /// it sees its victim, the fire burns 24 units in front of where the
    /// victim faces, at its feet.
    pub(super) fn fire(&mut self, id: ActorId, player: Option<SightBody>) {
        let Some(fire) = self.actors.get(id) else { return };
        let Some(ActorTarget::Actor(vile)) = fire.shooter else { return };
        let Some(vile) = self.actors.get(vile) else {
            return;
        };
        let Some(victim) = self.target_body(id, player) else { return };
        if !self.check_sight(vile.sight_body(), victim) {
            return;
        }
        let facing = match fire.target {
            Some(ActorTarget::Actor(other)) => self
                .actors
                .get(other)
                .map_or(0.0, |other| f64::from(other.angle_degrees)),
            _ => self.player_angle_degrees,
        };
        let (sin, cos) = facing.to_radians().sin_cos();
        let ahead = MapPoint {
            x: victim.position.x + FIRE_DISTANCE * cos,
            y: victim.position.y + FIRE_DISTANCE * sin,
        };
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
        let Some(vile) = self.actors.get(id) else { return };
        if !self.check_sight(vile.sight_body(), target) {
            return;
        }
        let (victim, fire) = (vile.target, vile.fire);
        if let Some(ActorTarget::Actor(victim)) = victim {
            self.damage_by_actor(victim, VILE_DAMAGE, id, player);
            if let Some(actor) = self.actors.get_mut(victim) {
                let mass = actor
                    .state
                    .map_or(PLAYER_MASS, |state| state.definition().mass);
                actor.momentum[2] = VILE_LAUNCH / f64::from(mass.max(1));
            }
        } else {
            self.player_hits.push(PlayerHit {
                damage: VILE_DAMAGE,
                rise: Some(VILE_LAUNCH / f64::from(PLAYER_MASS)),
                inflictor: vile.sight_body(),
                attacker: vile.position,
            });
        }
        let Some((fire, feet_z)) = fire
            .and_then(|fire| self.actors.get(fire))
            .map(|fire| (fire.id, fire.feet_z))
        else {
            return;
        };
        let (sin, cos) = angle.to_radians().sin_cos();
        let between = MapPoint {
            x: target.position.x - FIRE_DISTANCE * cos,
            y: target.position.y - FIRE_DISTANCE * sin,
        };
        self.set_actor_pose(fire, between, feet_z);
        self.radius_attack(fire, FIRE_DAMAGE, player);
    }
}

#[cfg(test)]
mod tests;
