//! The part of a level a saved game keeps: what play can change. The rest
//! comes from the map, which is loaded again first.

use std::collections::BTreeSet;

use redlink_definitions::LumpName;
use redlink_definitions::actors::ActorClass;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::actor::SavedActors;
use super::{
    ActorTarget, BossBrain, RuntimeActor, RuntimeLevel, RuntimeSector,
    RuntimeSectorId, RuntimeThingId,
};
use crate::level::{LevelOptions, LineCrossing};
use crate::random::GameplayRandom;
use crate::specials::SectorSpecial;

/// Why a saved game cannot go on in the loaded map.
/// See the [example](crate::SavedWorld).
#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum RestoreError {
    /// The save refers to something the map does not have.
    #[error("the save uses {kind} {index}, which the map does not have")]
    NotInMap {
        /// What is missing, such as `sector`.
        kind: &'static str,
        /// Its number in the map.
        index: usize,
    },
    /// The save is of a map with another number of sectors.
    #[error("the save has {saved} sectors, but the map has {map}")]
    SectorCount {
        /// Sectors in the save.
        saved: usize,
        /// Sectors in the loaded map.
        map: usize,
    },
    /// An actor or weapon is in a state the game's definitions do not have.
    #[error("{class:?} is in unknown state {state}")]
    UnknownState {
        /// The class of the actor or weapon.
        class: ActorClass,
        /// The number of the state.
        state: u32,
    },
    /// An actor's record contradicts itself or the other actors.
    #[error("actor {0} of the save is damaged")]
    DamagedActor(usize),
    /// The boss brain's next target is not one of its targets.
    #[error("the boss brain of the save is damaged")]
    DamagedBossBrain,
}

/// What play can change in a sector.
#[derive(Debug, Deserialize, Serialize)]
struct SavedSector {
    floor_height: f64,
    floor_flat: Option<LumpName>,
    ceiling_height: f64,
    ceiling_flat: Option<LumpName>,
    light_level: i32,
    /// The sector's special if play changed it, else that of the map.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    changed_special: Option<SectorSpecial>,
    /// What gave the sector its colormap if play changed it, else the map.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    changed_colormap: Option<LineCrossing>,
    sound_target: Option<ActorTarget>,
}

impl SavedSector {
    fn of(sector: &RuntimeSector, initial: &RuntimeSector) -> Self {
        let changed = sector.special != initial.special;
        Self {
            floor_height: sector.floor_height,
            floor_flat: sector.floor_flat,
            ceiling_height: sector.ceiling_height,
            ceiling_flat: sector.ceiling_flat,
            light_level: sector.light_level,
            changed_special: changed.then_some(sector.special),
            changed_colormap: sector
                .colormap
                .filter(|_| sector.colormap != initial.colormap),
            sound_target: sector.sound_target,
        }
    }

    fn apply(self, sector: &mut RuntimeSector) {
        sector.floor_height = self.floor_height;
        sector.floor_flat = self.floor_flat;
        sector.ceiling_height = self.ceiling_height;
        sector.ceiling_flat = self.ceiling_flat;
        sector.light_level = self.light_level;
        if let Some(special) = self.changed_special {
            sector.special = special;
        }
        if self.changed_colormap.is_some() {
            sector.colormap = self.changed_colormap;
        }
        sector.sound_target = self.sound_target;
    }
}

/// What play has changed in a level.
#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct SavedLevel {
    pub(crate) options: LevelOptions,
    level_tics: u32,
    kills: u32,
    found_secrets: u32,
    sectors: Vec<SavedSector>,
    /// Lines whose special play has changed, with its number now, 0 for one
    /// used up.
    changed_lines: Vec<(usize, i32)>,
    /// Map things picked up.
    collected_things: BTreeSet<RuntimeThingId>,
    /// Keys not picked up yet.
    keys: Vec<RuntimeThingId>,
    random: GameplayRandom,
    actors: SavedActors,
    brain: BossBrain,
}

impl RuntimeLevel {
    /// What play has changed, taken between two tics.
    pub(crate) fn save(&self) -> SavedLevel {
        SavedLevel {
            options: self.options(),
            level_tics: self.level_tics,
            kills: self.kills,
            found_secrets: self.found_secrets,
            sectors: self
                .sectors
                .iter()
                .zip(&self.initial_sectors)
                .map(|(sector, initial)| SavedSector::of(sector, initial))
                .collect(),
            changed_lines: self.changed_lines(),
            collected_things: self.collected_things.clone(),
            keys: self.keys.iter().map(|key| key.id).collect(),
            random: self.random.clone(),
            actors: self.actors.save(),
            brain: self.brain.clone(),
        }
    }

    /// Puts `saved` over this level, newly started from the same map. After
    /// an error the level is of no use.
    pub(crate) fn restore(
        &mut self,
        saved: SavedLevel,
    ) -> Result<(), RestoreError> {
        let SavedLevel {
            options,
            level_tics,
            kills,
            found_secrets,
            sectors,
            changed_lines,
            collected_things,
            keys,
            random,
            actors,
            brain,
        } = saved;
        let (saved, map) = (sectors.len(), self.sectors.len());
        if saved != map {
            return Err(RestoreError::SectorCount { saved, map });
        }
        for by in sectors.iter().filter_map(|it| it.changed_colormap) {
            self.check_line(by.line)?;
        }
        for (sector, saved) in self.sectors.iter_mut().zip(sectors) {
            saved.apply(sector);
        }
        for (line, special) in changed_lines {
            self.check_line(line)?;
            self.set_line_special(line, special);
        }
        for &thing in collected_things.iter().chain(&keys) {
            self.check_thing(thing)?;
        }
        self.collected_things = collected_things;
        self.keys.retain(|key| keys.contains(&key.id));
        self.actors.restore(actors)?;
        self.restore_actor_states()?;
        self.check_actors()?;
        if brain.next != 0 && brain.next >= brain.targets.len() {
            return Err(RestoreError::DamagedBossBrain);
        }
        self.skill = options.skill;
        self.monsters_enabled = !options.no_monsters;
        self.fast = options.fast;
        self.respawn = options.respawn;
        self.level_tics = level_tics;
        self.kills = kills;
        self.found_secrets = found_secrets;
        self.random = random;
        self.brain = brain;
        self.events.clear();
        // Drawn things may differ from those of the level just started.
        self.thing_pickup_revision = self.thing_pickup_revision.wrapping_add(1);
        Ok(())
    }

    fn changed_lines(&self) -> Vec<(usize, i32)> {
        self.lines
            .iter()
            .zip(&self.initial_lines)
            .enumerate()
            .filter(|(_, (line, initial))| line.special != initial.special)
            .map(|(index, (line, _))| (index, line.special.raw))
            .collect()
    }

    /// Looks the actors' states up in this level's definitions.
    fn restore_actor_states(&mut self) -> Result<(), RestoreError> {
        let game = self.definitions();
        let ids: Vec<_> = self.actors.iter().map(RuntimeActor::id).collect();
        for id in ids {
            if let Some(actor) = self.actor_mut(id)
                && let Some(state) = &mut actor.state
            {
                *state = state.restored(game)?;
            }
        }
        Ok(())
    }

    /// Checks that what the actors refer to is in the map.
    fn check_actors(&self) -> Result<(), RestoreError> {
        for actor in self.actors.iter() {
            actor.map_thing.map_or(Ok(()), |id| self.check_thing(id))?;
            actor.shot_sector.map_or(Ok(()), |id| self.check_sector(id))?;
        }
        Ok(())
    }

    fn check_thing(&self, id: RuntimeThingId) -> Result<(), RestoreError> {
        in_map("thing", id.index(), self.things.len())
    }

    pub(crate) fn check_sector(
        &self,
        id: RuntimeSectorId,
    ) -> Result<(), RestoreError> {
        in_map("sector", id.index(), self.sectors.len())
    }

    pub(crate) fn check_line(&self, index: usize) -> Result<(), RestoreError> {
        in_map("line", index, self.lines.len())
    }
}

/// Fails unless the map has more than `index` of `kind`.
fn in_map(
    kind: &'static str,
    index: usize,
    count: usize,
) -> Result<(), RestoreError> {
    if index < count {
        Ok(())
    } else {
        Err(RestoreError::NotInMap { kind, index })
    }
}

#[cfg(test)]
mod tests;
