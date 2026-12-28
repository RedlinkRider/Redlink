//! Storage for every live actor: slots whose ids carry a generation, and the
//! blockmap blocks each actor is linked to.

use super::blocklinks;
use super::{
    ActorId, ActorSpawnError, Balance, MoveDirection, RuntimeActor,
    RuntimeActorSpawn,
};
use crate::level::MapPoint;
use crate::level::runtime::saved::RestoreError;
use redlink_definitions::actors::ActorFlags;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Live actors, each linked to every blockmap block its box touches, as
/// Helion links them, so a query visits only the blocks its own box
/// touches.
#[derive(Clone, Debug)]
pub(in crate::level::runtime) struct ActorArena {
    slots: Vec<ActorSlot>,
    free: Vec<usize>,
    blocks: blocklinks::BlockLinks,
}

/// The reach of the original's movement checks beyond the mover. Source:
/// `MAXRADIUS`.
const CLASSIC_MAX_RADIUS: f64 = 32.0;
/// Blocks per axis beyond which a query visits every actor instead.
const MAX_ACTOR_QUERY_BLOCKS: i64 = 64;

#[derive(Clone, Debug)]
struct ActorSlot {
    generation: u32,
    actor: Option<RuntimeActor>,
    /// The blocks the actor is linked to, which hold its box or more.
    links: BlockRange,
}

/// Every actor in a saved game, with the slots its ID and those of its
/// targets refer to.
#[derive(Debug, Deserialize, Serialize)]
pub(in crate::level::runtime) struct SavedActors {
    slots: Vec<SavedSlot>,
    /// Empty slots in the order they are used again, last first.
    free: Vec<usize>,
}

#[derive(Debug, Deserialize, Serialize)]
struct SavedSlot {
    generation: u32,
    actor: Option<RuntimeActor>,
}

/// The blocks from `min` to `max`, both included.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct BlockRange {
    min: (i64, i64),
    max: (i64, i64),
}

impl BlockRange {
    fn blocks(self) -> impl Iterator<Item = (i64, i64)> {
        (self.min.1..=self.max.1)
            .flat_map(move |y| (self.min.0..=self.max.0).map(move |x| (x, y)))
    }

    /// The block where a query over `self` first meets `links`, so an actor
    /// linked to several blocks is found once.
    fn first_shared(self, links: Self) -> (i64, i64) {
        (self.min.0.max(links.min.0), self.min.1.max(links.min.1))
    }

    fn is_bounded(self) -> bool {
        self.max.0.saturating_sub(self.min.0) <= MAX_ACTOR_QUERY_BLOCKS
            && self.max.1.saturating_sub(self.min.1) <= MAX_ACTOR_QUERY_BLOCKS
    }
}

impl ActorArena {
    /// Actors linked to blocks counted from `origin`, over a grid of
    /// `extent` blocks along x and y.
    pub(in crate::level::runtime) fn new(
        origin: MapPoint,
        extent: (i64, i64),
    ) -> Self {
        Self {
            slots: Vec::new(),
            free: Vec::new(),
            blocks: blocklinks::BlockLinks::new(origin, extent),
        }
    }

    pub(in crate::level::runtime) fn save(&self) -> SavedActors {
        let slots = self
            .slots
            .iter()
            .map(|&ActorSlot { generation, actor, .. }| SavedSlot {
                generation,
                actor,
            })
            .collect();
        SavedActors { slots, free: self.free.clone() }
    }

    /// Replaces every actor with the saved ones and links them again.
    pub(in crate::level::runtime) fn restore(
        &mut self,
        saved: SavedActors,
    ) -> Result<(), RestoreError> {
        for slot in 0..self.slots.len() {
            self.unlink(slot);
        }
        self.slots.clear();
        for (slot, SavedSlot { generation, actor }) in
            saved.slots.into_iter().enumerate()
        {
            let links = actor
                .map(|actor| self.actor_blocks(actor.position, actor.radius));
            let fits = actor.is_none_or(|actor| {
                actor.id == ActorId { slot, generation }
                    && actor.radius >= 0.0
                    && actor.angle_degrees <= 360
            });
            if !fits || !links.is_none_or(BlockRange::is_bounded) {
                return Err(RestoreError::DamagedActor(slot));
            }
            self.slots.push(ActorSlot {
                generation,
                actor,
                links: BlockRange::default(),
            });
            if let Some(links) = links {
                self.link(slot, links);
            }
        }
        let mut unused = BTreeSet::new();
        for &slot in &saved.free {
            let empty =
                self.slots.get(slot).is_some_and(|slot| slot.actor.is_none());
            if !empty || !unused.insert(slot) {
                return Err(RestoreError::DamagedActor(slot));
            }
        }
        self.free = saved.free;
        Ok(())
    }

    fn block(&self, position: MapPoint) -> (i64, i64) {
        self.blocks.block(position)
    }

    fn box_blocks(&self, min: MapPoint, max: MapPoint) -> BlockRange {
        BlockRange { min: self.block(min), max: self.block(max) }
    }

    fn actor_blocks(&self, position: MapPoint, radius: f64) -> BlockRange {
        let radius = radius.max(0.0);
        let (min, max) = position.box_around(radius);
        self.box_blocks(min, max)
    }

    fn link(&mut self, slot: usize, links: BlockRange) {
        for block in links.blocks() {
            self.blocks.link(block, slot);
        }
        if let Some(entry) = self.slots.get_mut(slot) {
            entry.links = links;
        }
    }

    fn unlink(&mut self, slot: usize) {
        let Some(links) = self.slots.get(slot).map(|entry| entry.links) else {
            return;
        };
        for block in links.blocks() {
            self.blocks.unlink(block, slot);
        }
    }

    /// Links an actor again when its box has moved into other blocks.
    pub(in crate::level::runtime) fn relink(&mut self, id: ActorId) {
        let Some(actor) = self.get(id) else { return };
        let links = self.actor_blocks(actor.position, actor.radius);
        if self.slots.get(id.slot).is_some_and(|slot| slot.links != links) {
            self.unlink(id.slot);
            self.link(id.slot, links);
        }
    }

    /// Counts blocks from `origin` and files every actor again.
    #[cfg(test)]
    pub(in crate::level::runtime) fn set_origin(&mut self, origin: MapPoint) {
        self.blocks = self.blocks.with_origin(origin);
        let linked: Vec<_> = self
            .slots
            .iter()
            .enumerate()
            .filter_map(|(slot, entry)| {
                let actor = entry.actor?;
                Some((slot, self.actor_blocks(actor.position, actor.radius)))
            })
            .collect();
        for (slot, links) in linked {
            self.link(slot, links);
        }
    }

    pub(super) fn spawn(
        &mut self,
        spawn: RuntimeActorSpawn,
        grounded: bool,
        map_thing: Option<super::super::RuntimeThingId>,
        type_id: Option<u16>,
        angle_degrees: u16,
    ) -> Result<ActorId, ActorSpawnError> {
        let slot_index = if let Some(index) = self.free.pop() {
            index
        } else {
            let index = self.slots.len();
            if index == usize::MAX {
                return Err(ActorSpawnError::TooManyActors);
            }
            self.slots.push(ActorSlot {
                generation: 0,
                actor: None,
                links: BlockRange::default(),
            });
            index
        };
        let slot = self
            .slots
            .get_mut(slot_index)
            .ok_or(ActorSpawnError::TooManyActors)?;
        let id = ActorId { slot: slot_index, generation: slot.generation };
        slot.actor = Some(RuntimeActor {
            id,
            position: spawn.position,
            feet_z: spawn.feet_z,
            previous_pose: (spawn.position, spawn.feet_z),
            radius: spawn.radius,
            height: spawn.height,
            health: spawn.health,
            flags: ActorFlags {
                solid: spawn.solid && spawn.health > 0,
                shootable: true,
                ..ActorFlags::default()
            },
            grounded,
            map_thing,
            type_id,
            angle_degrees,
            state: None,
            target: None,
            last_enemy: None,
            move_direction: Some(MoveDirection::East),
            move_count: 0,
            reaction_time: 0,
            just_attacked: false,
            just_hit: false,
            threshold: 0,
            momentum: [0.0; 3],
            shooter: None,
            ambush: false,
            dropped: false,
            skull_fly: false,
            fire: None,
            in_float: false,
            shot_sector: None,
            armed: false,
            backing: 0,
            carried: false,
            balance: Balance::default(),
            pursuit: 0,
            tracer: None,
        });
        let links = self.actor_blocks(spawn.position, spawn.radius);
        self.link(slot_index, links);
        Ok(id)
    }

    /// Moves an actor and its block links.
    pub(super) fn set_position(
        &mut self,
        id: ActorId,
        position: MapPoint,
    ) -> bool {
        let Some(actor) = self.get_mut(id) else { return false };
        actor.position = position;
        self.relink(id);
        true
    }

    /// Actors whose box may touch a box of `radius` around `position`, in no
    /// particular order. `classic` finds instead those whose center is in a
    /// block within `MAXRADIUS` of that box, as the original's movement
    /// checks do.
    pub(in crate::level::runtime) fn near(
        &self,
        position: MapPoint,
        radius: f64,
        classic: bool,
    ) -> impl Iterator<Item = &RuntimeActor> {
        let reach =
            radius.max(0.0) + if classic { CLASSIC_MAX_RADIUS } else { 0.0 };
        let (min, max) = position.box_around(reach);
        let centered =
            classic.then(|| self.centered_in(self.box_blocks(min, max)));
        let touching = (!classic).then(|| self.in_box(min, max));
        centered.into_iter().flatten().chain(touching.into_iter().flatten())
    }

    /// Actors whose box may touch the box from `min` to `max`, in no
    /// particular order.
    pub(in crate::level::runtime) fn in_box(
        &self,
        min: MapPoint,
        max: MapPoint,
    ) -> impl Iterator<Item = &RuntimeActor> {
        let query = self.box_blocks(min, max);
        let bounded = query.is_bounded();
        let linked = bounded.then(|| {
            query.blocks().flat_map(move |block| {
                self.linked(block).filter_map(move |(links, actor)| {
                    (query.first_shared(links) == block).then_some(actor)
                })
            })
        });
        let every = (!bounded).then(|| self.iter());
        linked.into_iter().flatten().chain(every.into_iter().flatten())
    }

    /// Actors whose center is in a block of `query`.
    fn centered_in(
        &self,
        query: BlockRange,
    ) -> impl Iterator<Item = &RuntimeActor> {
        let bounded = query.is_bounded();
        let linked = bounded.then(|| {
            query.blocks().flat_map(move |block| self.in_block(block))
        });
        let every = (!bounded).then(|| {
            self.iter().filter(move |actor| {
                let (x, y) = self.block(actor.position);
                (query.min.0..=query.max.0).contains(&x)
                    && (query.min.1..=query.max.1).contains(&y)
            })
        });
        linked.into_iter().flatten().chain(every.into_iter().flatten())
    }

    /// The actors linked to `block`, with the blocks each is linked to.
    fn linked(
        &self,
        block: (i64, i64),
    ) -> impl Iterator<Item = (BlockRange, &RuntimeActor)> {
        self.blocks.get(block).iter().filter_map(|&slot| {
            let entry = self.slots.get(slot)?;
            Some((entry.links, entry.actor.as_ref()?))
        })
    }

    /// Actors whose center is in `block`.
    pub(in crate::level::runtime) fn in_block(
        &self,
        block: (i64, i64),
    ) -> impl Iterator<Item = &RuntimeActor> {
        self.linked(block)
            .map(|(_, actor)| actor)
            .filter(move |actor| self.block(actor.position) == block)
    }

    pub(in crate::level::runtime) fn remove(
        &mut self,
        id: ActorId,
    ) -> Option<RuntimeActor> {
        let slot = self.slots.get_mut(id.slot)?;
        if slot.generation != id.generation {
            return None;
        }
        let actor = slot.actor.take()?;
        if let Some(generation) = slot.generation.checked_add(1) {
            slot.generation = generation;
            self.free.push(id.slot);
        }
        self.unlink(id.slot);
        Some(actor)
    }

    pub(super) fn get(&self, id: ActorId) -> Option<&RuntimeActor> {
        let slot = self.slots.get(id.slot)?;
        (slot.generation == id.generation).then_some(slot.actor.as_ref()?)
    }

    pub(super) fn get_mut(&mut self, id: ActorId) -> Option<&mut RuntimeActor> {
        let slot = self.slots.get_mut(id.slot)?;
        (slot.generation == id.generation).then_some(slot.actor.as_mut()?)
    }

    pub(in crate::level::runtime) fn iter(
        &self,
    ) -> impl Iterator<Item = &RuntimeActor> + Clone {
        self.slots.iter().filter_map(|slot| slot.actor.as_ref())
    }
}
