//! Classic damage to actors: pain and waking up.

use super::super::{RuntimeLevel, SightBody};
use super::{ActorId, ActorTarget};
use redlink_definitions::actors::StateLabel;

impl RuntimeLevel {
    /// Classic `P_DamageMobj` against an actor: takes `amount` from a living
    /// shootable actor's health and returns the health lost. A survivor
    /// may enter its `Pain` state by its pain chance. When `attacker`, the
    /// player, dealt the damage, the actor targets it and, if still in its
    /// first `Spawn` state, wakes up.
    pub fn damage_actor(
        &mut self,
        id: ActorId,
        amount: u16,
        attacker: Option<SightBody>,
    ) -> Option<u16> {
        let actor = self.actors.get_mut(id)?;
        if !actor.is_shootable() {
            return Some(0);
        }
        let previous = actor.health;
        actor.health = previous.saturating_sub(amount);
        let lost = previous - actor.health;
        if actor.health == 0 {
            return Some(lost);
        }
        let pain_chance =
            actor.state.map_or(0, |state| state.definition().pain_chance);
        if u16::from(self.random.byte()) < pain_chance {
            if let Some(actor) = self.actors.get_mut(id) {
                actor.just_hit = true;
            }
            self.enter_label(id, StateLabel::Pain, attacker);
        }
        let actor = self.actors.get_mut(id)?;
        actor.reaction_time = 0;
        if attacker.is_some() {
            actor.target = Some(ActorTarget::Player);
            let idle = actor
                .state
                .is_some_and(|state| state.is_entry(StateLabel::Spawn));
            if idle {
                self.enter_label(id, StateLabel::See, attacker);
            }
        }
        Some(lost)
    }
}

#[cfg(test)]
mod tests;
