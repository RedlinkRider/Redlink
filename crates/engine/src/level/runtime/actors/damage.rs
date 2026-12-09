//! Classic damage to actors: pain, waking up and death.

use super::super::{RuntimeLevel, SightBody};
use super::{ActorId, ActorTarget};
use redlink_definitions::actors::StateLabel;

impl RuntimeLevel {
    /// Monsters killed and monsters counted for the intermission, as
    /// classic `killcount` and `totalkills`.
    #[must_use]
    pub fn kill_totals(&self) -> (u32, u32) {
        let total = self
            .actors()
            .filter(|actor| {
                actor
                    .state
                    .is_some_and(|state| state.definition().flags.count_kill)
            })
            .count();
        (self.kills, u32::try_from(total).unwrap_or(u32::MAX))
    }

    /// Classic `P_DamageMobj` against an actor: takes `amount` from a living
    /// shootable actor's health and returns the health lost. Damage from
    /// `attacker` thrusts the actor away from it. A survivor
    /// may enter its `Pain` state by its pain chance. When `attacker`, the
    /// player, dealt the damage, the actor targets it and, if still in its
    /// first `Spawn` state, wakes up.
    pub fn damage_actor(
        &mut self,
        id: ActorId,
        amount: u16,
        attacker: Option<SightBody>,
    ) -> Option<u16> {
        if !self.actors.get(id)?.is_shootable() {
            return Some(0);
        }
        if let Some(attacker) = attacker {
            self.thrust_actor(id, amount, attacker);
        }
        let actor = self.actors.get_mut(id)?;
        let previous = actor.health;
        actor.health = previous.saturating_sub(amount);
        let lost = previous - actor.health;
        if actor.health == 0 {
            let overkill = actor.state.is_some_and(|state| {
                u32::from(amount)
                    > u32::from(previous) + u32::from(state.definition().health)
            });
            self.kill_actor(id, overkill, attacker);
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

    /// Classic `P_KillMobj`: a counted monster's death adds to the player's
    /// kills, as every death does in single player. The actor shrinks to a
    /// quarter of its height and enters its `XDeath` state on an `overkill` hit, or else its
    /// `Death` state, shortened by up to 3 tics. An actor without states
    /// stops blocking at once.
    fn kill_actor(
        &mut self,
        id: ActorId,
        overkill: bool,
        attacker: Option<SightBody>,
    ) {
        let Some(actor) = self.actors.get_mut(id) else { return };
        actor.height /= 4.0;
        let Some(definition) = actor.state.map(|state| state.definition())
        else {
            actor.solid = false;
            return;
        };
        if definition.flags.count_kill {
            self.kills = self.kills.saturating_add(1);
        }
        let label = if overkill && definition.states.xdeath.is_some() {
            StateLabel::XDeath
        } else {
            StateLabel::Death
        };
        self.enter_label(id, label, attacker);
        let shorten = self.random.byte() & 3;
        if let Some(state) =
            self.actors.get_mut(id).and_then(|actor| actor.state.as_mut())
        {
            state.shorten_tics(shorten);
        }
    }
}

#[cfg(test)]
mod tests;
