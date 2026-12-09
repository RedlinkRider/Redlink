//! Splash damage around explosions.

use super::super::{MapPoint, RuntimeLevel, SightBody};
use super::damage::DamageSource;
use super::{ActorId, ActorTarget, PlayerHit};
use crate::player::PLAYER_RADIUS;
use redlink_definitions::actors::ActorClass;

/// Damage at the center of an explosion. Source: `A_Explode`.
const EXPLOSION_DAMAGE: f64 = 128.0;

impl RuntimeLevel {
    /// `Explode`: every shootable body in sight of the explosion takes 128
    /// damage less its distance, along the farther axis, from the
    /// explosion to its edge. Cyberdemons and spider masterminds take none.
    /// Source: `P_RadiusAttack`.
    pub(super) fn explode(&mut self, id: ActorId, player: Option<SightBody>) {
        let Some(bomb) = self.actors.get(id) else { return };
        let spot = bomb.sight_body();
        let shooter = bomb.shooter;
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
                let damage =
                    splash_damage(spot.position, actor.position, actor.radius)?;
                self.check_sight(actor.sight_body(), spot)
                    .then_some((actor.id(), damage))
            })
            .collect();
        let source = shooter.map(|shooter| DamageSource {
            attacker: ActorTarget::Actor(shooter),
            inflictor: spot,
        });
        for (victim, damage) in victims {
            self.damage_by(victim, damage, source, player);
        }
        let Some(player) = player else { return };
        let Some(damage) =
            splash_damage(spot.position, player.position, PLAYER_RADIUS)
        else {
            return;
        };
        if self.check_sight(player, spot) {
            let attacker = shooter
                .and_then(|shooter| self.actors.get(shooter))
                .map_or(spot.position, |shooter| shooter.position);
            self.player_hits.push(PlayerHit {
                damage,
                inflictor: spot,
                attacker,
            });
        }
    }
}

/// The splash damage at a body of `radius` centered at `center`, if any.
fn splash_damage(spot: MapPoint, center: MapPoint, radius: f64) -> Option<u16> {
    let reach = (spot.x - center.x).abs().max((spot.y - center.y).abs());
    let distance = (reach - radius).floor().max(0.0);
    (distance < EXPLOSION_DAMAGE)
        .then_some((EXPLOSION_DAMAGE - distance) as u16)
}

#[cfg(test)]
mod tests;
