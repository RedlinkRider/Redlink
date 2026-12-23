//! The part of a level a saved game keeps: what play can change. The rest
//! comes from the map, which is loaded again first.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::actor::SavedActors;
use super::{BossBrain, RuntimeLevel};
use crate::level::LevelOptions;
use crate::random::GameplayRandom;

/// Why a saved game cannot go on in the loaded map.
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
    /// An actor's record contradicts itself or the other actors.
    #[error("actor {0} of the save is damaged")]
    DamagedActor(usize),
    /// The boss brain's next target is not one of its targets.
    #[error("the boss brain of the save is damaged")]
    DamagedBossBrain,
}

/// What play has changed in a level.
#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct SavedLevel {
    options: LevelOptions,
    level_tics: u32,
    kills: u32,
    random: GameplayRandom,
    actors: SavedActors,
    brain: BossBrain,
}

#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the whole world is saved in a later step")
)]
impl RuntimeLevel {
    /// What play has changed, taken between two tics.
    pub(crate) fn save(&self) -> SavedLevel {
        SavedLevel {
            options: self.options(),
            level_tics: self.level_tics,
            kills: self.kills,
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
        let SavedLevel { options, level_tics, kills, random, actors, brain } =
            saved;
        self.actors.restore(actors)?;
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
        self.random = random;
        self.brain = brain;
        self.events.clear();
        // Drawn things may differ from those of the level just started.
        self.thing_pickup_revision = self.thing_pickup_revision.wrapping_add(1);
        Ok(())
    }

    /// Checks that what the actors refer to is in the map.
    fn check_actors(&self) -> Result<(), RestoreError> {
        for actor in self.actors.iter() {
            if let Some(thing) = actor.map_thing
                && self.thing(thing).is_none()
            {
                let index = thing.index();
                return Err(RestoreError::NotInMap { kind: "thing", index });
            }
            if let Some(sector) = actor.shot_sector
                && self.sector(sector).is_none()
            {
                let index = sector.index();
                return Err(RestoreError::NotInMap { kind: "sector", index });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
