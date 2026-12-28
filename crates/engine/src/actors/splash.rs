//! Splash damage around explosions.

use super::damage::DamageSource;
use crate::level::{
    ActorId, MapPoint, PLAYER_RADIUS, RuntimeActor, RuntimeLevel, SightBody,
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
        let full = damage;
        let Some(bomb) = self.actor(id) else { return };
        let spot = bomb.sight_body();
        let shooter = bomb.shooter.or(bomb.target);
        let bomb = *bomb;
        let victims: Vec<_> = self
            .actors()
            .filter(|actor| actor.id() != id && actor.is_shootable())
            .filter(|actor| splash_hurts(actor, &bomb))
            .filter_map(|actor| {
                let damage = splash_damage(
                    full,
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
            self.damage_by(victim, damage, Some(source), player);
        }
        let Some(player) = player else { return };
        let Some(damage) =
            splash_damage(full, spot.position, player.position, PLAYER_RADIUS)
        else {
            return;
        };
        if self.check_sight(player, spot) {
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

/// The splash damage of `full` at a body of `radius` centered at `center`,
/// if any.
fn splash_damage(
    full: u16,
    spot: MapPoint,
    center: MapPoint,
    radius: f64,
) -> Option<u16> {
    let full = f64::from(full);
    let reach = (spot.x - center.x).abs().max((spot.y - center.y).abs());
    let distance = (reach - radius).floor().max(0.0);
    (distance < full).then_some((full - distance) as u16)
}

#[cfg(test)]
mod tests;
