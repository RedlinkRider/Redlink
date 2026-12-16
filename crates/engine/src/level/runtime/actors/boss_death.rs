//! Map specials that the death of a map's last boss of a class starts.

use super::super::{RuntimeLevel, SightBody};
use super::ActorId;
use redlink_definitions::actors::{
    ActorClass, BossDeathEffect, KEEN_DEATH_EFFECT,
};

impl RuntimeLevel {
    /// `BossDeath`: once no other actor of the dying boss's class lives,
    /// queues the map's boss death effects for that class, while the player
    /// lives.
    pub(super) fn boss_death(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) {
        if player.is_none() {
            return;
        }
        let Some(boss) = self.last_of_class(id) else { return };
        let effects =
            self.boss_deaths.iter().filter(|special| special.class == boss);
        self.events
            .boss_death_effects
            .extend(effects.map(|special| special.effect));
    }

    /// `KeenDie`: drops the corpse and, once no other Commander Keen lives,
    /// queues the doors tagged 666 to open.
    pub(super) fn keen_die(&mut self, id: ActorId) {
        if let Some(actor) = self.actors.get_mut(id) {
            actor.solid = false;
        }
        if self.last_of_class(id).is_some() {
            self.events.boss_death_effects.push(KEEN_DEATH_EFFECT);
        }
    }

    /// The sector tags a boss death on this map can act on: the map's own
    /// specials, and Commander Keen's door when the map has a Keen.
    pub(crate) fn boss_death_tags(&self) -> Vec<u16> {
        let has_keen = self.actors.iter().any(|actor| {
            actor.state().map(|state| state.definition().class)
                == Some(ActorClass::CommanderKeen)
        });
        let keen = has_keen.then_some(KEEN_DEATH_EFFECT);
        self.boss_deaths
            .iter()
            .map(|special| special.effect)
            .chain(keen)
            .filter_map(BossDeathEffect::tag)
            .collect()
    }

    /// The class of actor `id` when no other actor of its class lives.
    fn last_of_class(&self, id: ActorId) -> Option<ActorClass> {
        let class = |actor: &super::RuntimeActor| {
            actor.state().map(|state| state.definition().class)
        };
        let boss = self.actors.get(id).and_then(class)?;
        let others_live = self.actors.iter().any(|actor| {
            actor.id() != id && actor.is_alive() && class(actor) == Some(boss)
        });
        (!others_live).then_some(boss)
    }

    /// Takes the boss death effects due since the last call.
    pub(crate) fn take_boss_death_effects(&mut self) -> Vec<BossDeathEffect> {
        std::mem::take(&mut self.events.boss_death_effects)
    }
}

#[cfg(test)]
mod tests;
