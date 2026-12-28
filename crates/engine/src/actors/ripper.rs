//! Missiles that fly on through what they hurt. Source: MBF21's `RIP` flag.

use super::actions::class_sound;
use super::damage::DamageSource;
use crate::level::{
    ActorId, ActorTarget, RuntimeActor, RuntimeLevel, SightBody,
};

impl RuntimeLevel {
    /// Hurts every body that ripping missile `id` is in, as often as it is
    /// there after a move: each takes 1 to 8 times the missile's damage, bleeds
    /// and is not pushed.
    pub(super) fn rip_bodies(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) {
        let Some(missile) = self.actor(id).copied() else { return };
        let mut victims: Vec<_> = self
            .actors_near(missile.position(), missile.radius())
            .filter(|actor| {
                actor.id() != id
                    && Some(ActorTarget::Actor(actor.id())) != missile.shooter
                    && overlap(&missile, actor)
                    && self.is_hurt_by(&missile, actor.id())
            })
            .map(|actor| (actor.id(), actor.bleeds()))
            .collect();
        victims.sort_unstable();
        let inflictor = missile.sight_body();
        for (victim, bleeds) in victims {
            let damage = self.rip(id, inflictor, bleeds);
            let source = missile.shooter.map(|attacker| DamageSource {
                attacker: Some(attacker),
                inflictor,
                thrusts: false,
            });
            self.damage_by(victim, damage, source, player);
        }
        let Some(body) = player else { return };
        if missile.shooter == Some(ActorTarget::Player)
            || !super::chase::overlaps_player(
                &missile,
                missile.position(),
                body,
            )
        {
            return;
        }
        let damage = self.rip(id, inflictor, true);
        let attacker = self
            .shooter_position(missile.shooter, player)
            .unwrap_or(missile.position());
        self.queue_player_rip(damage, inflictor, attacker);
    }

    /// The blood, the sound and the damage of one rip.
    fn rip(&mut self, id: ActorId, missile: SightBody, bleeds: bool) -> u16 {
        if bleeds {
            self.spawn_rip_blood(missile.position, missile.feet_z);
        }
        self.actor_sound(
            id,
            class_sound(self.definitions(), |sounds| sounds.rip),
        );
        self.impact_damage(id)
    }
}

fn overlap(missile: &RuntimeActor, other: &RuntimeActor) -> bool {
    let reach = missile.radius() + other.radius();
    (missile.position().x - other.position().x).abs() < reach
        && (missile.position().y - other.position().y).abs() < reach
        && missile.feet_z < other.feet_z + other.height
        && other.feet_z < missile.feet_z + missile.height
}

#[cfg(test)]
mod tests;
