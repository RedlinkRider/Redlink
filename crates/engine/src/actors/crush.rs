//! Corpses and dropped items crushed by moving sectors.

use crate::level::{
    PositionCheck, PositionQueryInput, RuntimeActor, RuntimeLevel,
    RuntimeSectorId, query_position,
};
use redlink_definitions::StateId;
use redlink_definitions::actors::StateLabel;

impl RuntimeLevel {
    /// Classic `PIT_ChangeSector` for bodies that are not alive, after a
    /// plane of `sector` moved: a corpse that no longer fits turns into gibs
    /// with no size, and an item a monster dropped vanishes. Touchy things
    /// die first.
    pub(crate) fn crush_corpses(&mut self, sector: RuntimeSectorId) {
        self.crush_touchy(sector);
        let crushed: Vec<_> = self
            .squeezed_actors(sector, |actor| {
                (!actor.is_alive() || actor.dropped)
                    && actor
                        .state
                        .is_none_or(|state| state.id() != StateId::GIBS)
            })
            .map(|actor| (actor.id(), actor.dropped))
            .collect();
        for (id, dropped) in crushed {
            if dropped {
                self.remove_actor(id);
                continue;
            }
            let Some(actor) = self.actor_mut(id) else { continue };
            let Some(gibs) = actor
                .state
                .and_then(|state| state.enter_label(StateLabel::Crush))
            else {
                continue;
            };
            actor.state = Some(gibs);
            actor.flags.solid = false;
            self.flatten_actor(id);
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
        let bounds = self.sector_box(sector);
        self.actors()
            .filter(move |actor| {
                bounds.is_some_and(|bounds| {
                    bounds.is_near(actor.position(), actor.radius())
                }) && chosen(actor)
            })
            .filter_map(move |actor| {
                let body = actor.body_at(actor.position());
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

    /// Whether `body` stands in `sector` or reaches into it over a line.
    /// Source: `touching_sectorlist`.
    pub(crate) fn reaches_into(
        &self,
        sector: RuntimeSectorId,
        body: PositionQueryInput,
    ) -> bool {
        self.opening_in(sector, body).is_some()
    }

    /// The sector `body` stands in and every one it reaches into over a
    /// line, with repeats. Source: `P_CreateSecNodeList`.
    pub(crate) fn sectors_reached(
        &self,
        body: PositionQueryInput,
    ) -> Vec<RuntimeSectorId> {
        let Some(query) = query_position(self, body) else {
            return Vec::new();
        };
        let lines = query.contacted_lines.iter();
        lines
            .filter_map(|&line| self.line(line))
            .flat_map(|line| [line.front, line.back])
            .flatten()
            .chain([query.geometry.sector])
            .collect()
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
