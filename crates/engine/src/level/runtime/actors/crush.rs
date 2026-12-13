//! Corpses and dropped items crushed by moving sectors.

use std::collections::BTreeSet;

use super::super::{RuntimeLevel, RuntimeSectorId};
use super::RuntimeActor;
use crate::player::{PositionCheck, PositionQueryInput, query_position};
use redlink_definitions::actors::StateLabel;

impl RuntimeLevel {
    /// Classic `PIT_ChangeSector` for bodies that are not alive, in the
    /// sectors whose planes `moved`: a corpse that no longer fits turns
    /// into gibs with no size, and an item a monster dropped vanishes.
    pub(crate) fn crush_corpses(&mut self, moved: &[RuntimeSectorId]) {
        if moved.is_empty() {
            return;
        }
        let crushed: BTreeSet<_> = moved
            .iter()
            .flat_map(|&sector| {
                self.squeezed_actors(sector, |actor| {
                    (!actor.is_alive() || actor.dropped)
                        && actor.state.is_none_or(|state| {
                            state.label() != StateLabel::Crush
                        })
                })
            })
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

    /// The actors `chosen` by the caller that reach into `sector` and have no
    /// room for their height there.
    pub(crate) fn squeezed_actors(
        &self,
        sector: RuntimeSectorId,
        chosen: impl Fn(&RuntimeActor) -> bool,
    ) -> impl Iterator<Item = &RuntimeActor> {
        let bounds = self.sector_boxes.get(sector.0).copied().flatten();
        self.actors().filter(move |actor| {
            bounds.is_some_and(|bounds| {
                bounds.is_near(actor.position, actor.radius)
            }) && chosen(actor)
                && self.is_squeezed(
                    sector,
                    PositionQueryInput {
                        position: actor.position,
                        feet_z: actor.feet_z,
                        radius: actor.radius,
                        height: actor.height,
                        ignore_actor: Some(actor.id),
                        missile: false,
                    },
                )
        })
    }

    /// Whether `body` reaches into `sector`, and the floors and ceilings it
    /// reaches leave less room than its height. Source: `P_ThingHeightClip`.
    pub(crate) fn is_squeezed(
        &self,
        sector: RuntimeSectorId,
        body: PositionQueryInput,
    ) -> bool {
        query_position(self, body).is_some_and(|query| {
            let PositionCheck { floor_z, ceiling_z, .. } = query.geometry;
            ceiling_z - floor_z < body.height
                && (query.geometry.sector == sector
                    || query.contacted_lines.iter().any(|&line| {
                        self.line(line).is_some_and(|line| {
                            [line.front, line.back].contains(&Some(sector))
                        })
                    }))
        })
    }
}

#[cfg(test)]
mod tests;
