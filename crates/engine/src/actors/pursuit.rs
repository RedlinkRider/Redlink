//! When a monster turns from one enemy to another. Boom's monsters remember an
//! earlier enemy, and MBF's look for another when they lose sight of theirs.

use super::damage::BASE_THRESHOLD;
use super::friends::is_healthy;
use crate::level::{ActorId, ActorTarget, RuntimeLevel, SightBody};
use redlink_definitions::actors::StateLabel;

/// `Chase` calls between two thoughts about the target. Source:
/// `BASETHRESHOLD`.
const PURSUIT_CALLS: u8 = 100;
/// The random byte below which a monster that found a healthy friend stops
/// looking for one in need. Source: `P_HelpFriend`.
const NO_NEED_ROLL: u8 = 180;

impl RuntimeLevel {
    /// Whether one of actor `id` and `other` fights for the player, and the
    /// other against.
    pub(super) fn are_enemies(&self, id: ActorId, other: ActorTarget) -> bool {
        self.is_friend(id)
            != match other {
                ActorTarget::Player => true,
                ActorTarget::Actor(other) => self.is_friend(other),
            }
    }

    fn is_living_target(
        &self,
        target: ActorTarget,
        player: Option<SightBody>,
    ) -> bool {
        match target {
            ActorTarget::Player => player.is_some(),
            ActorTarget::Actor(id) => {
                self.actor(id).is_some_and(|actor| actor.is_shootable())
            }
        }
    }

    /// Keeps the target of actor `id`, which is about to turn on `attacker`,
    /// as its last enemy, unless it has a more important one: the player, or
    /// anyone of the other side. Source: `P_DamageMobj` in Boom and MBF.
    pub(super) fn remember_enemy(
        &mut self,
        id: ActorId,
        attacker: ActorTarget,
        player: Option<SightBody>,
    ) {
        if !self.profile().monsters_remember_enemies() {
            return;
        }
        let Some(actor) = self.actor(id) else { return };
        let target = actor.target;
        let keeps = actor.last_enemy.is_some_and(|last| {
            self.is_living_target(last, player)
                && (self.are_enemies(id, last) || target == Some(attacker))
        });
        if !keeps && let Some(actor) = self.actor_mut(id) {
            actor.last_enemy = target;
        }
    }

    /// Lets actor `id` go after its last enemy again, seen or not, if that one
    /// still lives. Source: `lastenemy` in `P_LookForMonsters`.
    pub(super) fn return_to_last_enemy(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) -> bool {
        if !self.profile().monsters_remember_enemies() {
            return false;
        }
        let Some(last) = self.actor(id).and_then(|actor| actor.last_enemy)
        else {
            return false;
        };
        if !self.is_living_target(last, player) || self.are_friends(id, last) {
            return false;
        }
        let Some(actor) = self.actor_mut(id) else { return false };
        actor.target = actor.last_enemy.take();
        true
    }

    /// Whether actor `id` turns from its `target` to another, once it is not
    /// set on it any more. It may help a friend. From time to time it looks for
    /// a new one, unless it sees an enemy that it fights. A friend that only
    /// bites and has not lately goes back to the player. Source: `A_Chase` in
    /// MBF.
    pub(super) fn changes_target(
        &mut self,
        id: ActorId,
        target: SightBody,
        player: Option<SightBody>,
    ) -> bool {
        let Some(actor) = self.actor(id) else { return false };
        if actor.threshold != 0 {
            return false;
        }
        let friend = actor.flags().friend;
        if self.helps_friend(id) {
            return true;
        }
        if !friend && !self.profile().monsters_rethink_targets() {
            return false;
        }
        let Some(actor) = self.actor_mut(id) else { return false };
        if actor.pursuit > 0 {
            actor.pursuit -= 1;
            return false;
        }
        actor.pursuit = PURSUIT_CALLS;
        if !self.fights_in_sight(id, target)
            && self.look_for_target(id, player, true)
        {
            return true;
        }
        let Some(actor) = self.actor_mut(id).filter(|_| friend) else {
            return false;
        };
        !actor.state().is_some_and(|it| it.has(StateLabel::Missile))
            && !std::mem::take(&mut actor.just_hit)
            && self.return_to_player(id, player)
    }

    /// Whether actor `id` sees its `target` and has a reason to fight it.
    fn fights_in_sight(&self, id: ActorId, target: SightBody) -> bool {
        let Some(actor) = self.actor(id) else { return false };
        let has_reason = actor.target.is_some_and(|other| {
            self.are_enemies(id, other)
                || !actor.flags().friend && self.profile().monsters_infight()
        });
        has_reason && self.check_sight(actor.sight_body(), target)
    }

    /// Lets actor `id`, unless it is badly hurt itself, turn on whoever hurts a
    /// friend that has lost over half of its health. Source: `P_HelpFriend`.
    fn helps_friend(&mut self, id: ActorId) -> bool {
        if !self.profile().monsters_help_friends() {
            return false;
        }
        let Some(actor) = self.actor(id) else { return false };
        let full = actor.state().map_or(0, |it| it.definition().health);
        if actor.health().saturating_mul(3) < full {
            return false;
        }
        let own = actor.target;
        let side = self.sides.with(actor).to_vec();
        for friend in side {
            let Some(friend) = self.actor(friend) else { continue };
            if is_healthy(friend) {
                if self.random_mut().byte() < NO_NEED_ROLL {
                    return false;
                }
                continue;
            }
            let hurt_by = friend.target.filter(|_| friend.just_hit);
            let Some(ActorTarget::Actor(enemy)) =
                hurt_by.filter(|_| hurt_by != own)
            else {
                continue;
            };
            if self.are_enemies(id, ActorTarget::Actor(enemy))
                && self.targets_monster(id, enemy, true)
            {
                if let Some(actor) = self.actor_mut(id) {
                    actor.threshold = BASE_THRESHOLD;
                }
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests;
