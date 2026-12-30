//! Map specials that the death of a map's last boss of a class starts.

use crate::level::{ActorId, RuntimeActor, RuntimeLevel, SightBody};
use redlink_definitions::actors::{
    ActorClass, BossDeathEffect, KEEN_DEATH_EFFECT,
};
use redlink_definitions::{Boss, BossAction};

impl RuntimeLevel {
    /// `BossDeath`: once no other actor of the dying boss's class lives,
    /// queues the map's boss death effects for its flags, or the boss actions
    /// that the WAD has instead, while the player lives.
    pub(super) fn boss_death(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) {
        if player.is_none() {
            return;
        }
        let Some(actor) = self.actor(id) else { return };
        let flags = actor.flags().mbf21;
        if !self.is_last_of_class(id) {
            return;
        }
        for special in self.boss_deaths() {
            if flags.has(special.flag) {
                self.queue_boss_death_effect(special.effect);
            }
        }
        for action in self.boss_actions_for(id) {
            self.queue_line_effect(id, action.into());
        }
    }

    /// `KeenDie`: drops the corpse and, once no other Commander Keen lives,
    /// queues the doors tagged 666 to open.
    pub(super) fn keen_die(&mut self, id: ActorId) {
        if let Some(actor) = self.actor_mut(id) {
            actor.flags.solid = false;
        }
        if self.is_last_of_class(id) {
            self.queue_boss_death_effect(KEEN_DEATH_EFFECT);
        }
    }

    /// The sector tags a boss death on this map can act on: the map's own
    /// specials, and Commander Keen's door when the map has a Keen.
    pub(crate) fn boss_death_tags(&self) -> Vec<u16> {
        let has_keen = self.actors().any(|actor| {
            actor.state().map(|state| state.class())
                == Some(ActorClass::CommanderKeen)
        });
        let keen = has_keen.then_some(KEEN_DEATH_EFFECT);
        self.boss_deaths()
            .iter()
            .map(|special| special.effect)
            .chain(keen)
            .filter_map(BossDeathEffect::tag)
            .collect()
    }

    /// The WAD's boss actions for the class of actor `id`.
    fn boss_actions_for(&self, id: ActorId) -> Vec<BossAction> {
        let state = self.actor(id).and_then(RuntimeActor::state);
        let Some(class) = state.map(|state| state.class()) else {
            return Vec::new();
        };
        let is_class = |boss| match boss {
            Boss::Thing(number) => {
                class.thing_number().map(u32::from) == Some(number)
            }
            Boss::EditorNumber(number) => self
                .definitions()
                .map_thing(number)
                .is_some_and(|thing| thing.class == class),
        };
        let actions = self.boss_actions.iter().copied();
        actions.filter(|action| is_class(action.boss)).collect()
    }

    /// Whether no other actor of the class of actor `id` lives.
    fn is_last_of_class(&self, id: ActorId) -> bool {
        let class =
            |actor: &RuntimeActor| actor.state().map(|state| state.class());
        let boss = self.actor(id).and_then(class);
        boss.is_some()
            && !self.actors().any(|actor| {
                actor.id() != id && actor.is_alive() && class(actor) == boss
            })
    }
}

#[cfg(test)]
mod tests;
