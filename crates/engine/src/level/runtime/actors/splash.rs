//! Splash damage around explosions.

use super::super::{MapPoint, RuntimeLevel, SightBody};
use super::damage::DamageSource;
use super::{ActorId, PlayerHit};
use crate::player::PLAYER_RADIUS;
use redlink_definitions::actors::ActorClass;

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
    /// along the farther axis, from `id` to its edge. Cyberdemons and spider
    /// masterminds take none.
    pub(super) fn radius_attack(
        &mut self,
        id: ActorId,
        damage: u16,
        player: Option<SightBody>,
    ) {
        let full = damage;
        let Some(bomb) = self.actors.get(id) else { return };
        let spot = bomb.sight_body();
        let shooter = bomb.shooter.or(bomb.target);
        let victims: Vec<_> = self
            .actors
            .iter()
            .filter(|actor| actor.id() != id && actor.is_shootable())
            .filter(|actor| {
                let class = actor.state.map(|state| state.definition().class);
                !matches!(
                    class,
                    Some(ActorClass::Cyberdemon | ActorClass::SpiderMastermind)
                )
            })
            .filter_map(|actor| {
                let damage = splash_damage(
                    full,
                    spot.position,
                    actor.position,
                    actor.radius,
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
            self.events.player_hits.push(PlayerHit {
                damage,
                rise: None,
                inflictor: spot,
                attacker,
            });
        }
    }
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
