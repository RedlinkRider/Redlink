//! Classic codepointers that actor states run on entry.

use super::super::{MapPoint, RuntimeLevel, SightBody};
use super::{ActorId, ActorState, ActorTarget};
use redlink_definitions::actors::{CodePointer, StateLabel};

/// Distance within which a monster notices a player behind it, in map units.
const MELEE_RANGE: f64 = 64.0;

impl RuntimeLevel {
    pub(super) fn run_codepointer(
        &mut self,
        id: ActorId,
        codepointer: CodePointer,
        player: Option<SightBody>,
    ) {
        if codepointer == CodePointer::Look {
            self.look(id, player);
        }
    }

    /// Enters `state` and runs its codepointer, as classic state changes do.
    fn enter_state(
        &mut self,
        id: ActorId,
        state: ActorState,
        player: Option<SightBody>,
    ) {
        let Some(actor) = self.actors.get_mut(id) else { return };
        actor.state = Some(state);
        if let Some(codepointer) = state.action() {
            self.run_codepointer(id, codepointer, player);
        }
    }

    /// `Look`: targets a live player the actor sees in front of it, or
    /// behind it within melee range, and enters the `See` state.
    fn look(&mut self, id: ActorId, player: Option<SightBody>) {
        let (Some(player), Some(actor)) = (player, self.actors.get(id)) else {
            return;
        };
        let looker = SightBody {
            position: actor.position,
            feet_z: actor.feet_z,
            height: actor.height,
        };
        let see = actor.state.and_then(|state| {
            ActorState::enter(state.definition(), StateLabel::See, 0)
        });
        let Some(see) = see else { return };
        if !notices(actor.position, actor.angle_degrees, player.position)
            || !self.check_sight(looker, player)
        {
            return;
        }
        if let Some(actor) = self.actors.get_mut(id) {
            actor.target = Some(ActorTarget::Player);
        }
        self.enter_state(id, see, Some(player));
    }
}

/// Whether `target` is in the front half of an actor's view, or within
/// melee range behind it.
fn notices(actor: MapPoint, angle_degrees: u16, target: MapPoint) -> bool {
    let (dx, dy) = (target.x - actor.x, target.y - actor.y);
    let relative = (dy.atan2(dx).to_degrees() - f64::from(angle_degrees))
        .rem_euclid(360.0);
    relative <= 90.0
        || relative >= 270.0
        || approx_distance(dx, dy) <= MELEE_RANGE
}

/// Classic `P_AproxDistance`: the octagonal distance estimate monsters use.
pub(super) fn approx_distance(dx: f64, dy: f64) -> f64 {
    let (dx, dy) = (dx.abs(), dy.abs());
    dx + dy - dx.min(dy) / 2.0
}

#[cfg(test)]
mod tests;
