//! Corpses and dropped items crushed by moving sectors.

use super::super::{RuntimeLevel, RuntimeSectorId};
use super::RuntimeActor;
use crate::player::{PositionQueryInput, query_position};
use redlink_definitions::actors::StateLabel;

impl RuntimeLevel {
    /// Classic `PIT_ChangeSector` for bodies that are not alive, in the
    /// sectors whose planes `moved`: a corpse that no longer fits turns
    /// into gibs with no size, and an item a monster dropped vanishes.
    pub(crate) fn crush_corpses(&mut self, moved: &[RuntimeSectorId]) {
        if moved.is_empty() {
            return;
        }
        let crushed: Vec<_> = self
            .actors()
            .filter(|actor| !actor.is_alive() || actor.dropped)
            .filter(|actor| {
                actor
                    .state
                    .is_none_or(|state| state.label() != StateLabel::Crush)
            })
            .filter(|actor| {
                self.point_sector(actor.position)
                    .is_ok_and(|sector| moved.contains(&sector))
            })
            .filter(|actor| !self.has_height_room(actor))
            .map(|actor| (actor.id, actor.dropped))
            .collect();
        for (id, dropped) in crushed {
            if dropped {
                self.actors.remove(id);
                continue;
            }
            let Some(actor) = self.actors.get_mut(id) else { continue };
            let Some(gibs) = actor
                .state
                .and_then(|state| state.enter_label(StateLabel::Crush))
            else {
                continue;
            };
            actor.state = Some(gibs);
            actor.radius = 0.0;
            actor.height = 0.0;
            actor.solid = false;
        }
    }

    /// Whether the floor and ceiling the actor's radius reaches leave room
    /// for its height. Source: `P_ThingHeightClip`.
    fn has_height_room(&self, actor: &RuntimeActor) -> bool {
        query_position(
            self,
            PositionQueryInput {
                position: actor.position,
                feet_z: actor.feet_z,
                radius: actor.radius,
                height: actor.height,
                ignore_actor: Some(actor.id),
                missile: false,
            },
        )
        .is_none_or(|query| {
            query.geometry.ceiling_z - query.geometry.floor_z >= actor.height
        })
    }
}

#[cfg(test)]
mod tests;
