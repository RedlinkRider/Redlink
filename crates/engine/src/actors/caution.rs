//! What MBF's monsters watch out for as they walk: ceilings that move, and
//! the edge of a lift that their target is on.

use crate::level::{
    ActorId, CeilingDirection, MapPoint, RuntimeLevel, SightBody,
};

/// The random byte below which a monster stops as it leaves the lift. Source:
/// `P_SmartMove`.
const STAY_ON_LIFT_ROLL: u8 = 230;
/// The random byte below which a monster stops as it gets below a rising
/// ceiling. Below a sinking one it always does.
const RISING_CEILING_ROLL: u8 = 200;

impl RuntimeLevel {
    /// [`Self::move_actor`], after which the actor mostly picks another way if
    /// the step brought it below a moving ceiling or off its target's lift.
    /// Source: `P_SmartMove` in MBF.
    pub(super) fn careful_step(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) -> bool {
        let stays_on_lift = self.shares_lift_with_target(id, player);
        let avoids = self.profile().monsters_avoid_moving_ceilings();
        let was_below = avoids && self.ceiling_moves_over(id).is_some();
        if !self.move_actor(id, player) {
            return false;
        }
        let leaves_lift = stays_on_lift
            && self.random_mut().byte() < STAY_ON_LIFT_ROLL
            && !self.actor(id).is_some_and(|it| self.is_on_lift(it.position()));
        let turns_back = leaves_lift
            || avoids
                && !was_below
                && match self.ceiling_moves_over(id) {
                    None => false,
                    Some(CeilingDirection::Down) => true,
                    Some(CeilingDirection::Up) => {
                        self.random_mut().byte() < RISING_CEILING_ROLL
                    }
                };
        if turns_back && let Some(actor) = self.actor_mut(id) {
            actor.move_direction = None;
        }
        true
    }

    /// Whether actor `id` stands on a lift with its target, or on others with
    /// the same tag, and the rules have it stay there.
    fn shares_lift_with_target(
        &self,
        id: ActorId,
        player: Option<SightBody>,
    ) -> bool {
        if !self.profile().monsters_stay_on_lifts() {
            return false;
        }
        let (Some(actor), Some(target)) =
            (self.actor(id), self.target_body(id, player))
        else {
            return false;
        };
        let tag = |at| self.sector_at(at).map(|sector| sector.tag);
        let own = actor.position();
        self.is_on_lift(own) && tag(own) == tag(target.position)
    }

    /// Whether the sector at `position` is a lift, one in motion or one that a
    /// line can start. Source: `P_IsOnLift`.
    pub(super) fn is_on_lift(&self, position: MapPoint) -> bool {
        let Ok(id) = self.point_sector(position) else { return false };
        self.moving.lifts.contains(&id)
            || self
                .sector(id)
                .is_some_and(|sector| self.lift_tags.contains(&sector.tag))
    }

    /// Which way the ceilings over actor `id` move, if any does; down counts
    /// before up. Source: `P_IsUnderDamage`.
    pub(super) fn ceiling_moves_over(
        &self,
        id: ActorId,
    ) -> Option<CeilingDirection> {
        if self.moving.ceilings.is_empty() {
            return None;
        }
        let actor = self.actor(id)?;
        self.sectors_reached(actor.body_at(actor.position()))
            .iter()
            .filter_map(|sector| self.moving.ceilings.get(sector))
            .max()
            .copied()
    }
}

#[cfg(test)]
mod tests;
