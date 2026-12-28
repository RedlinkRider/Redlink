//! Action functions that go to another state than the next.

use super::attack::angle_between;
use super::flags::FlagWords;
use crate::level::{
    ActorId, ActorState, ActorTarget, MapPoint, RuntimeActor, RuntimeLevel,
    SightBody, approx_distance,
};
use redlink_definitions::actors::ActionFunction;
use redlink_definitions::{StateArguments, StateId};

/// The state an action function goes to.
pub(super) struct Jump {
    pub(super) state: StateId,
    /// Whether it goes there whenever it gets here again.
    pub(super) certain: bool,
}

/// The distance or angle that `arguments` have at `index`, 0 if left out.
pub(super) fn fixed(arguments: StateArguments, index: usize) -> f64 {
    f64::from(arguments.get(index).unwrap_or_default()) / 65536.0
}

/// Whether `action` does nothing but maybe go to another state.
pub(super) const fn is_jump(action: ActionFunction) -> bool {
    matches!(
        action,
        ActionFunction::RandomJump
            | ActionFunction::JumpIfHealthBelow
            | ActionFunction::JumpIfTargetInSight
            | ActionFunction::JumpIfTargetCloser
            | ActionFunction::JumpIfFlagsSet
            | ActionFunction::JumpIfTracerInSight
            | ActionFunction::JumpIfTracerCloser
    )
}

impl RuntimeLevel {
    /// Where the jump `action` of actor `id` in `state` goes this time, if it
    /// does.
    pub(super) fn jump(
        &mut self,
        id: ActorId,
        state: ActorState,
        action: ActionFunction,
        player: Option<SightBody>,
    ) -> Option<Jump> {
        if action == ActionFunction::RandomJump {
            return self.random_jump(state);
        }
        let arguments = state.arguments();
        let actor = self.actor(id)?;
        let target = match action {
            ActionFunction::JumpIfTracerInSight
            | ActionFunction::JumpIfTracerCloser => actor.sought(),
            _ => actor.owner_or_target(),
        };
        let holds = match action {
            ActionFunction::JumpIfHealthBelow => {
                actor.health < arguments.get(1).unwrap_or_default()
            }
            ActionFunction::JumpIfTargetInSight
            | ActionFunction::JumpIfTracerInSight => {
                self.sees(actor, target, fixed(arguments, 1), player)
            }
            ActionFunction::JumpIfTargetCloser
            | ActionFunction::JumpIfTracerCloser => {
                self.is_closer(actor, target, fixed(arguments, 1), player)
            }
            ActionFunction::JumpIfFlagsSet => {
                self.has_flags(id, FlagWords::from_arguments(arguments, 1))
            }
            _ => false,
        };
        let state = state.game().jump_from(state.id()).filter(|_| holds)?;
        Some(Jump { state, certain: true })
    }

    /// The state `RandomJump` in `state` goes to this time, if it does.
    fn random_jump(&mut self, state: ActorState) -> Option<Jump> {
        let chance = state.misc()[1];
        let jumps = i32::from(self.random_mut().byte()) < chance;
        let state = state.game().jump_from(state.id())?;
        jumps.then_some(Jump { state, certain: chance > i32::from(u8::MAX) })
    }

    /// Whether `actor` sees `other` within `field_of_view` degrees around
    /// where it faces, or all around for 0. Source: `P_CheckFov`.
    pub(super) fn sees(
        &self,
        actor: &RuntimeActor,
        other: Option<ActorTarget>,
        field_of_view: f64,
        player: Option<SightBody>,
    ) -> bool {
        self.body_of(other, player).is_some_and(|other| {
            is_in_view(actor, other.position, field_of_view)
                && self.check_sight(actor.sight_body(), other)
        })
    }

    /// Whether `other` is nearer to `actor` than `distance`.
    pub(super) fn is_closer(
        &self,
        actor: &RuntimeActor,
        other: Option<ActorTarget>,
        distance: f64,
        player: Option<SightBody>,
    ) -> bool {
        self.body_of(other, player).is_some_and(|other| {
            let from = actor.position();
            approx_distance(
                other.position.x - from.x,
                other.position.y - from.y,
            ) < distance
        })
    }

    /// The body of `target`, dead or alive, but only of a live player.
    fn body_of(
        &self,
        target: Option<ActorTarget>,
        player: Option<SightBody>,
    ) -> Option<SightBody> {
        match target? {
            ActorTarget::Player => player,
            ActorTarget::Actor(id) => {
                self.actor(id).map(RuntimeActor::sight_body)
            }
        }
    }
}

/// Whether `spot` is within `field_of_view` degrees around where `actor`
/// faces, or anywhere for 0.
pub(super) fn is_in_view(
    actor: &RuntimeActor,
    spot: MapPoint,
    field_of_view: f64,
) -> bool {
    if field_of_view == 0.0 {
        return true;
    }
    let off =
        angle_between(actor.position(), spot) - f64::from(actor.angle_degrees);
    let off = off.rem_euclid(360.0);
    off.min(360.0 - off) <= field_of_view / 2.0
}

#[cfg(test)]
mod tests;
