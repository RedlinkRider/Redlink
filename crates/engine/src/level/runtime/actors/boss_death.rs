//! Map specials that the death of a map's last boss of a class starts.

use super::super::{RuntimeLevel, SightBody};
use super::ActorId;
use redlink_definitions::actors::BossDeathEffect;

impl RuntimeLevel {
    /// `BossDeath`: once no other actor of the dying boss's class lives,
    /// queues the map's boss death effects for that class, while the player
    /// lives.
    pub(super) fn boss_death(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) {
        let class = |actor: &super::RuntimeActor| {
            actor.state().map(|state| state.definition().class)
        };
        let Some(boss) = self.actors.get(id).and_then(class) else { return };
        if player.is_none() {
            return;
        }
        let others_live = self.actors.iter().any(|actor| {
            actor.id() != id && actor.is_alive() && class(actor) == Some(boss)
        });
        if others_live {
            return;
        }
        let effects =
            self.boss_deaths.iter().filter(|special| special.class == boss);
        self.boss_death_effects.extend(effects.map(|special| special.effect));
    }

    /// Takes the boss death effects due since the last call.
    pub(crate) fn take_boss_death_effects(&mut self) -> Vec<BossDeathEffect> {
        std::mem::take(&mut self.boss_death_effects)
    }
}

#[cfg(test)]
mod tests;
