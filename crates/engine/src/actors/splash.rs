//! Splash damage around explosions.

use super::damage::DamageSource;
use crate::level::{
    ActorId, ActorTarget, MapPoint, PLAYER_RADIUS, RuntimeActor, RuntimeLevel,
    SightBody,
};
use redlink_definitions::actors::Mbf21Flag;

/// Damage at the center of an explosion. Source: `A_Explode`.
const EXPLOSION_DAMAGE: u16 = 128;

impl RuntimeLevel {
    /// `Explode`: a [`Self::radius_attack`] of 128 damage.
    pub(super) fn explode(&mut self, id: ActorId, player: Option<SightBody>) {
        self.radius_attack(id, EXPLOSION_DAMAGE, player);
    }

    /// Classic `P_RadiusAttack` from actor `id` on behalf of its shooter,
    /// or of its target, which a barrel has if it survived an earlier hit:
    /// every shootable body in sight takes `damage` less its distance,
    /// along the farther axis, from `id` to its edge. Some monsters, such as
    /// cyberdemons, take none.
    pub(super) fn radius_attack(
        &mut self,
        id: ActorId,
        damage: u16,
        player: Option<SightBody>,
    ) {
        self.radius_damage(id, damage, damage, player);
    }

    /// [`Self::radius_attack`] that reaches as far as `radius`, whatever the
    /// damage. Source: MBF21's `P_RadiusAttack`.
    pub(super) fn radius_damage(
        &mut self,
        id: ActorId,
        damage: u16,
        radius: u16,
        player: Option<SightBody>,
    ) {
        let blast = Blast { damage, radius };
        let Some(bomb) = self.actor(id) else { return };
        let spot = bomb.sight_body();
        let shooter = bomb.shooter.or(bomb.target);
        let bomb = *bomb;
        // What a missile leaves of its damage to who fired it.
        let own = |damage: u16, victim| {
            let factor = bomb.state.map(|it| it.definition().self_damage);
            match factor.filter(|_| bomb.shooter == Some(victim)) {
                Some(factor) => (f64::from(damage) * factor) as u16,
                None => damage,
            }
        };
        let victims: Vec<_> = self
            .actors()
            .filter(|actor| actor.id() != id && actor.is_shootable())
            .filter(|actor| splash_hurts(actor, &bomb))
            .filter_map(|actor| {
                let damage = blast.damage_at(
                    spot.position,
                    actor.position(),
                    actor.radius(),
                )?;
                self.check_sight(actor.sight_body(), spot)
                    .then_some((actor.id(), damage))
            })
            .collect();
        let source =
            DamageSource { attacker: shooter, inflictor: spot, thrusts: true };
        for (victim, damage) in victims {
            let damage = own(damage, ActorTarget::Actor(victim));
            self.damage_by(victim, damage, Some(source), player);
        }
        let Some(player) = player else { return };
        let Some(damage) =
            blast.damage_at(spot.position, player.position, PLAYER_RADIUS)
        else {
            return;
        };
        if self.check_sight(player, spot) {
            let damage = own(damage, ActorTarget::Player);
            let attacker = self
                .shooter_position(shooter, Some(player))
                .unwrap_or(spot.position);
            self.queue_player_hit(damage, None, spot, attacker);
        }
    }
}

/// Whether `victim` takes splash damage from `bomb` at all. Source:
/// `PIT_RadiusAttack`, with MBF21's flags and groups.
fn splash_hurts(victim: &RuntimeActor, bomb: &RuntimeActor) -> bool {
    let flags = victim.flags().mbf21;
    let safe =
        flags.has(Mbf21Flag::NoRadiusDamage) || flags.has(Mbf21Flag::Boss);
    let forced = bomb.flags().mbf21.has(Mbf21Flag::ForceRadiusDamage);
    (!safe || forced) && !victim.groups().withstands_splash_of(bomb.groups())
}

/// The damage at the center of an explosion and how far it reaches.
#[derive(Clone, Copy)]
struct Blast {
    damage: u16,
    radius: u16,
}

impl Blast {
    /// The damage at a body of `radius` centered at `center`, if any.
    fn damage_at(
        self,
        spot: MapPoint,
        center: MapPoint,
        radius: f64,
    ) -> Option<u16> {
        let (full, limit) = (f64::from(self.damage), f64::from(self.radius));
        let reach = (spot.x - center.x).abs().max((spot.y - center.y).abs());
        let distance = (reach - radius).floor().max(0.0);
        let left = limit - distance;
        if left <= 0.0 {
            return None;
        }
        Some(if self.damage == self.radius {
            left as u16
        } else {
            ((full * left / limit).floor() + 1.0) as u16
        })
    }
}

#[cfg(test)]
mod tests;
