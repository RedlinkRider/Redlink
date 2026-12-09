//! The arch-vile's fire attack.

use super::super::{MapPoint, RuntimeLevel, SightBody};
use super::momentum::PLAYER_MASS;
use super::{ActorId, ActorState, ActorTarget, PlayerHit, RuntimeActorSpawn};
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
            actor.shooter = Some(id);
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
        let Some(vile) = fire.shooter.and_then(|vile| self.actors.get(vile))
        else {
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
