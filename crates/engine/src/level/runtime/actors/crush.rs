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
        self.actors_reaching(sector, chosen)
            .filter(|(actor, opening)| {
                opening.ceiling_z - opening.floor_z < actor.height
            })
            .map(|(actor, _)| actor)
    }

    /// The actors `chosen` by the caller that reach into `sector`, each with
    /// the highest floor and lowest ceiling it reaches.
    pub(crate) fn actors_reaching(
        &self,
        sector: RuntimeSectorId,
        chosen: impl Fn(&RuntimeActor) -> bool,
    ) -> impl Iterator<Item = (&RuntimeActor, PositionCheck)> {
        let bounds = self.sector_boxes.get(sector.0).copied().flatten();
        self.actors()
            .filter(move |actor| {
                bounds.is_some_and(|bounds| {
                    bounds.is_near(actor.position, actor.radius)
                }) && chosen(actor)
            })
            .filter_map(move |actor| {
                let body = PositionQueryInput {
                    position: actor.position,
                    feet_z: actor.feet_z,
                    radius: actor.radius,
                    height: actor.height,
                    ignore_actor: Some(actor.id),
                    missile: false,
                };
                Some((actor, self.opening_in(sector, body)?))
            })
    }

    /// Whether `body` reaches into `sector`, and the floors and ceilings it
    /// reaches leave less room than its height. Source: `P_ThingHeightClip`.
    pub(crate) fn is_squeezed(
        &self,
        sector: RuntimeSectorId,
        body: PositionQueryInput,
    ) -> bool {
        self.opening_in(sector, body).is_some_and(|opening| {
            opening.ceiling_z - opening.floor_z < body.height
        })
    }

    /// The floors and ceilings around `body`, if it reaches into `sector`.
    fn opening_in(
        &self,
        sector: RuntimeSectorId,
        body: PositionQueryInput,
    ) -> Option<PositionCheck> {
        let query = query_position(self, body)?;
        let reaches = query.geometry.sector == sector
            || query.contacted_lines.iter().any(|&line| {
                self.line(line).is_some_and(|line| {
                    [line.front, line.back].contains(&Some(sector))
                })
            });
        reaches.then_some(query.geometry)
    }
}

#[cfg(test)]
mod tests;
