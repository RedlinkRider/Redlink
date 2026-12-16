use super::{MapPoint, RuntimeLevel, SightBody, SkillLevel};
use crate::level::LineCrossing;
use redlink_definitions::actors::{StateLabel, doom_actor};
use thiserror::Error;

mod actions;
mod archvile;
mod attack;
mod blocklinks;
mod boss_death;
mod brain;
mod chase;
mod crush;
mod damage;
mod effects;
mod fatso;
mod missile;
mod momentum;
mod noise;
mod pain_elemental;
mod player_attack;
mod respawn;
mod revenant;
mod skull;
mod splash;
mod states;
mod teleport;

use chase::MoveDirection;
pub use states::ActorState;
pub(crate) use states::StateTic;

/// A generation-checked identity for one dynamic actor in a [`RuntimeLevel`].
///
/// Unlike [`RuntimeThingId`], this identity does not encode map order and is
/// invalidated when its actor is removed. Reused arena slots receive a new
/// generation, so stale handles cannot target a later actor.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct ActorId {
    slot: usize,
    generation: u32,
}

impl ActorId {
    /// Arena slot for diagnostics and stable ordering within one generation.
    #[must_use]
    pub const fn index(self) -> usize {
        self.slot
    }
}

/// What an actor is chasing or attacking.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActorTarget {
    Player,
    Actor(ActorId),
}

/// Initial collision body for a dynamic actor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RuntimeActorSpawn {
    pub position: MapPoint,
    pub feet_z: f64,
    pub radius: f64,
    pub height: f64,
    /// Hit points. Zero-health actors spawn dead and do not block movement.
    pub health: u16,
    /// Whether this actor blocks other occupants.
    pub solid: bool,
}

/// Engine-owned dynamic actor collision body and lifecycle identity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RuntimeActor {
    id: ActorId,
    position: MapPoint,
    feet_z: f64,
    /// Position and feet height at the start of the current tic.
    previous_pose: (MapPoint, f64),
    radius: f64,
    height: f64,
    health: u16,
    solid: bool,
    grounded: bool,
    map_thing: Option<super::RuntimeThingId>,
    type_id: Option<u16>,
    angle_degrees: u16,
    state: Option<ActorState>,
    target: Option<ActorTarget>,
    /// `None` when no direction is open.
    move_direction: Option<MoveDirection>,
    /// Steps left before `Chase` picks a new direction.
    move_count: i16,
    /// Tics left before a woken monster may fire a missile attack.
    reaction_time: u8,
    /// Set by a missile attack so the next `Chase` moves instead.
    just_attacked: bool,
    /// Set by pain so the next missile range check attacks at once.
    just_hit: bool,
    /// `Chase` calls left before damage may switch the target. Source:
    /// `threshold`.
    threshold: u8,
    /// Map units per tic along x, y and z.
    momentum: [f64; 3],
    /// The player or actor that fired this missile, which it passes
    /// through.
    shooter: Option<ActorTarget>,
    /// Whether noise alone does not wake this monster; it must also see
    /// the player. Source: `MF_AMBUSH` from map thing flag 8.
    ambush: bool,
    /// Whether this is an item a killed monster dropped. Source:
    /// `MF_DROPPED`.
    dropped: bool,
    /// Whether this lost soul is charging. Source: `MF_SKULLFLY`.
    skull_fly: bool,
    /// The arch-vile's fire. Source: `tracer`.
    fire: Option<ActorId>,
    /// Whether this floating monster last rose or sank to fit a move, so
    /// it does not also float toward its target. Source: `MF_INFLOAT`.
    in_float: bool,
    /// The sector the shot that left this puff came through, whose floor
    /// and ceiling hold it.
    shot_sector: Option<super::RuntimeSectorId>,
}

impl RuntimeActor {
    /// Stable identity until this actor is removed.
    #[must_use]
    pub const fn id(&self) -> ActorId {
        self.id
    }

    /// Horizontal map position.
    #[must_use]
    pub const fn position(&self) -> MapPoint {
        self.position
    }

    /// Feet height in map units.
    #[must_use]
    pub const fn feet_z(&self) -> f64 {
        self.feet_z
    }

    /// Position and feet height between the previous tic and this one, for
    /// drawing; `alpha` 0 is the previous tic and 1 the current one.
    #[must_use]
    pub fn interpolated_pose(&self, alpha: f64) -> (MapPoint, f64) {
        let (position, feet_z) = self.previous_pose;
        let lerp = |from: f64, to: f64| from + (to - from) * alpha;
        (
            MapPoint {
                x: lerp(position.x, self.position.x),
                y: lerp(position.y, self.position.y),
            },
            lerp(feet_z, self.feet_z),
        )
    }

    /// Collision radius in map units.
    #[must_use]
    pub const fn radius(&self) -> f64 {
        self.radius
    }

    /// Collision height in map units.
    #[must_use]
    pub const fn height(&self) -> f64 {
        self.height
    }

    /// Whether this actor blocks other occupants. A dying monster blocks
    /// until its `Fall` action.
    #[must_use]
    pub const fn is_solid(&self) -> bool {
        self.solid
    }

    /// Current hit points; zero means this actor is dead.
    #[must_use]
    pub const fn health(&self) -> u16 {
        self.health
    }

    /// Whether attacks can hurt this actor: a living one whose class, if
    /// any, is shootable.
    #[must_use]
    pub fn is_shootable(&self) -> bool {
        self.health > 0
            && self.state.is_none_or(|state| state.definition().flags.shootable)
    }

    /// Whether hits draw blood from this actor. Source: `MF_NOBLOOD`.
    pub(crate) fn bleeds(&self) -> bool {
        self.state.is_none_or(|state| !state.definition().flags.no_blood)
    }

    /// Whether this actor is alive.
    #[must_use]
    pub const fn is_alive(&self) -> bool {
        self.health > 0
    }

    /// Whether this actor stands on its current floor plane, or at rest on
    /// the highest floor its radius reaches.
    #[must_use]
    pub const fn grounded(&self) -> bool {
        self.grounded
    }

    /// Source map thing when spawned from a monster placement.
    #[must_use]
    pub const fn map_thing(&self) -> Option<super::RuntimeThingId> {
        self.map_thing
    }

    /// Doom editor number for a map-defined actor.
    #[must_use]
    pub const fn type_id(&self) -> Option<u16> {
        self.type_id
    }

    /// Facing angle in Doom map coordinates.
    #[must_use]
    pub const fn angle_degrees(&self) -> u16 {
        self.angle_degrees
    }

    /// Current state for an actor with a definition.
    #[must_use]
    pub const fn state(&self) -> Option<&ActorState> {
        self.state.as_ref()
    }

    /// What this actor is chasing, once it has woken.
    #[must_use]
    pub const fn target(&self) -> Option<ActorTarget> {
        self.target
    }

    /// Whether this is an item a killed monster dropped.
    #[must_use]
    pub const fn is_dropped(&self) -> bool {
        self.dropped
    }
}

/// A monster attack's hit on the player, for the sector movers to apply.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PlayerHit {
    pub(crate) damage: u16,
    /// Upward momentum the hit sets, in map units per tic, if any.
    pub(crate) rise: Option<f64>,
    /// What dealt the damage: the attacker, or its missile. Source:
    /// `inflictor`.
    pub(crate) inflictor: SightBody,
    /// Where the monster that attacked stood. Source: `source`.
    pub(crate) attacker: MapPoint,
}

/// Why a dynamic actor could not be added to a runtime level.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Error)]
pub enum ActorSpawnError {
    #[error("actor position or collision bounds are not finite and positive")]
    InvalidBounds,
    #[error("actor position is outside the runtime map")]
    OutsideLevel,
    #[error("actor arena has no representable slot")]
    TooManyActors,
}

/// Live actors, each linked to every blockmap block its box touches, as
/// Helion links them, so a query visits only the blocks its own box
/// touches.
#[derive(Clone, Debug)]
pub(super) struct ActorArena {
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

/// A map thing's angle rounded down to a multiple of 45 degrees, as classic
/// `P_SpawnMapThing` sets it. Maps store the angle as a signed 16-bit value.
fn spawn_angle_degrees(map_angle: u16) -> u16 {
    let angle = i16::from_ne_bytes(map_angle.to_ne_bytes());
    (angle / 45).rem_euclid(8).unsigned_abs() * 45
}

impl ActorArena {
    /// Actors linked to blocks counted from `origin`, over a grid of
    /// `extent` blocks along x and y.
    pub(super) fn new(origin: MapPoint, extent: (i64, i64)) -> Self {
        Self {
            slots: Vec::new(),
            free: Vec::new(),
            blocks: blocklinks::BlockLinks::new(origin, extent),
        }
    }

    fn block(&self, position: MapPoint) -> (i64, i64) {
        self.blocks.block(position)
    }

    fn box_blocks(&self, min: MapPoint, max: MapPoint) -> BlockRange {
        BlockRange { min: self.block(min), max: self.block(max) }
    }

    fn actor_blocks(&self, position: MapPoint, radius: f64) -> BlockRange {
        let radius = radius.max(0.0);
        self.box_blocks(
            MapPoint { x: position.x - radius, y: position.y - radius },
            MapPoint { x: position.x + radius, y: position.y + radius },
        )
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
    pub(super) fn relink(&mut self, id: ActorId) {
        let Some(actor) = self.get(id) else { return };
        let links = self.actor_blocks(actor.position, actor.radius);
        if self.slots.get(id.slot).is_some_and(|slot| slot.links != links) {
            self.unlink(id.slot);
            self.link(id.slot, links);
        }
    }

    /// Counts blocks from `origin` and files every actor again.
    #[cfg(test)]
    pub(super) fn set_origin(&mut self, origin: MapPoint) {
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

    fn spawn(
        &mut self,
        spawn: RuntimeActorSpawn,
        grounded: bool,
        map_thing: Option<super::RuntimeThingId>,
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
            solid: spawn.solid && spawn.health > 0,
            grounded,
            map_thing,
            type_id,
            angle_degrees,
            state: None,
            target: None,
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
        });
        let links = self.actor_blocks(spawn.position, spawn.radius);
        self.link(slot_index, links);
        Ok(id)
    }

    /// Moves an actor and its block links.
    fn set_position(&mut self, id: ActorId, position: MapPoint) -> bool {
        let Some(actor) = self.get_mut(id) else { return false };
        actor.position = position;
        self.relink(id);
        true
    }

    /// Actors whose box may touch a box of `radius` around `position`, in no
    /// particular order. `classic` finds instead those whose center is in a
    /// block within `MAXRADIUS` of that box, as the original's movement
    /// checks do.
    pub(super) fn near(
        &self,
        position: MapPoint,
        radius: f64,
        classic: bool,
    ) -> impl Iterator<Item = &RuntimeActor> {
        let reach =
            radius.max(0.0) + if classic { CLASSIC_MAX_RADIUS } else { 0.0 };
        let min = MapPoint { x: position.x - reach, y: position.y - reach };
        let max = MapPoint { x: position.x + reach, y: position.y + reach };
        let centered =
            classic.then(|| self.centered_in(self.box_blocks(min, max)));
        let touching = (!classic).then(|| self.in_box(min, max));
        centered.into_iter().flatten().chain(touching.into_iter().flatten())
    }

    /// Actors whose box may touch the box from `min` to `max`, in no
    /// particular order.
    pub(super) fn in_box(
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
    pub(super) fn in_block(
        &self,
        block: (i64, i64),
    ) -> impl Iterator<Item = &RuntimeActor> {
        self.linked(block)
            .map(|(_, actor)| actor)
            .filter(move |actor| self.block(actor.position) == block)
    }

    pub(super) fn remove(&mut self, id: ActorId) -> Option<RuntimeActor> {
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

    fn get(&self, id: ActorId) -> Option<&RuntimeActor> {
        let slot = self.slots.get(id.slot)?;
        (slot.generation == id.generation).then_some(slot.actor.as_ref()?)
    }

    fn get_mut(&mut self, id: ActorId) -> Option<&mut RuntimeActor> {
        let slot = self.slots.get_mut(id.slot)?;
        (slot.generation == id.generation).then_some(slot.actor.as_mut()?)
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &RuntimeActor> {
        self.slots.iter().filter_map(|slot| slot.actor.as_ref())
    }
}

impl RuntimeLevel {
    /// Spawns a dynamic collision body and assigns a generation-checked ID.
    ///
    /// Dynamic actors are separate from immutable map things. The spawn
    /// position must resolve to a map sector; callers may then use the actor
    /// query APIs for movement, mover clearance and combat traces.
    pub fn spawn_actor(
        &mut self,
        spawn: RuntimeActorSpawn,
    ) -> Result<ActorId, ActorSpawnError> {
        if !spawn.position.x.is_finite()
            || !spawn.position.y.is_finite()
            || !spawn.feet_z.is_finite()
            || !spawn.radius.is_finite()
            || spawn.radius <= 0.0
            || !spawn.height.is_finite()
            || spawn.height <= 0.0
        {
            return Err(ActorSpawnError::InvalidBounds);
        }
        let sector = self
            .point_sector(spawn.position)
            .ok()
            .and_then(|id| self.sector(id))
            .ok_or(ActorSpawnError::OutsideLevel)?;
        let grounded = spawn.feet_z == sector.floor_height;
        self.actors.spawn(spawn, grounded, None, None, 0)
    }

    pub(super) fn spawn_map_monster(
        &mut self,
        thing: &super::RuntimeThing,
        definition: crate::DoomMonsterDefinition,
    ) -> Result<ActorId, ActorSpawnError> {
        let actor = doom_actor(definition.type_id);
        let sector =
            self.sector(thing.sector).ok_or(ActorSpawnError::OutsideLevel)?;
        let feet_z = if actor.is_some_and(|actor| actor.flags.spawn_ceiling) {
            sector.ceiling_height - f64::from(definition.height)
        } else {
            sector.floor_height + thing.height
        };
        let spawn = RuntimeActorSpawn {
            position: thing.position,
            feet_z,
            radius: f64::from(definition.radius),
            height: f64::from(definition.height),
            health: definition.health,
            solid: actor.is_none_or(|actor| !actor.flags.no_blockmap),
        };
        if !spawn.feet_z.is_finite() {
            return Err(ActorSpawnError::InvalidBounds);
        }
        let sector = self
            .point_sector(spawn.position)
            .ok()
            .and_then(|id| self.sector(id))
            .ok_or(ActorSpawnError::OutsideLevel)?;
        let id = self.actors.spawn(
            spawn,
            spawn.feet_z == sector.floor_height,
            Some(thing.id),
            Some(definition.type_id),
            spawn_angle_degrees(thing.angle_degrees),
        )?;
        let state = actor
            .and_then(|actor| ActorState::enter(actor, StateLabel::Spawn, 0))
            .map(|state| {
                let mut state = state.with_fast_monsters(self.fast_monsters());
                state.randomize_tics(self.random.byte());
                state
            });
        let reaction_time = match (self.skill, state) {
            (SkillLevel::Nightmare, _) | (_, None) => 0,
            (_, Some(state)) => state.definition().reaction_time,
        };
        if let Some(actor) = self.actors.get_mut(id) {
            actor.state = state;
            actor.reaction_time = reaction_time;
            actor.ambush = thing.flags & super::DOOM_THING_AMBUSH != 0;
        }
        Ok(id)
    }

    /// Advances every actor's state by one tic, runs the action functions of
    /// states entered and removes actors whose sequence ends in `Stop`.
    /// `player` is the live player's body that monsters look for.
    pub(crate) fn step_actors(&mut self, player: Option<SightBody>) {
        // Actors spawned during the tic first act on the next one.
        let mut ids = std::mem::take(&mut self.step_ids);
        ids.clear();
        ids.extend(self.actors.iter().map(|actor| actor.id));
        for &id in &ids {
            if let Some(actor) = self.actors.get_mut(id) {
                actor.previous_pose = (actor.position, actor.feet_z);
            }
        }
        for &id in &ids {
            let Some(actor) = self.actors.get(id) else { continue };
            let missile = actor
                .state
                .is_some_and(|state| state.definition().flags.missile);
            if actor.skull_fly {
                self.fly_skull(id, player);
            } else if missile {
                if actor.momentum != [0.0; 3] && !self.fly_missile(id, player) {
                    continue;
                }
            } else if actor.state.is_some() {
                if actor.momentum[0] != 0.0 || actor.momentum[1] != 0.0 {
                    self.move_horizontally(id, player);
                }
                let falls = self.actors.get(id).is_some_and(|actor| {
                    actor.momentum[2] != 0.0 || !actor.grounded
                });
                if falls {
                    self.move_vertically(id, player);
                }
            }
            let lasts_forever = self
                .actors
                .get(id)
                .and_then(|actor| actor.state)
                .is_some_and(|state| state.tics() == -1);
            if lasts_forever {
                self.count_down_respawn(id, player);
                continue;
            }
            let Some(state) =
                self.actors.get_mut(id).and_then(|actor| actor.state.as_mut())
            else {
                continue;
            };
            match state.tic() {
                StateTic::Continue => {}
                StateTic::Entered => {
                    let entered = *state;
                    self.run_entered_state(id, entered, player);
                }
                StateTic::Remove => {
                    self.actors.remove(id);
                }
            }
        }
        self.step_ids = ids;
        self.level_tics = self.level_tics.wrapping_add(1);
    }

    /// Sets where the player faces, in degrees.
    pub(crate) const fn set_player_angle_degrees(&mut self, degrees: f64) {
        self.player_angle_degrees = degrees;
    }

    /// Sets whether the player is invisible.
    pub(crate) const fn set_player_shadow(&mut self, shadow: bool) {
        self.player_shadow = shadow;
    }

    /// Takes the monster hits on the player since the last call, in attack
    /// order, halved on the easiest skill. Source: `P_DamageMobj`.
    pub(crate) fn take_player_hits(&mut self) -> Vec<PlayerHit> {
        let mut hits = std::mem::take(&mut self.player_hits);
        for hit in &mut hits {
            hit.damage = self.player_damage(hit.damage);
        }
        hits
    }

    /// `damage` after the easiest skill halves what the player takes.
    pub(crate) const fn player_damage(&self, damage: u16) -> u16 {
        if matches!(self.skill, SkillLevel::Baby) {
            damage >> 1
        } else {
            damage
        }
    }

    /// Takes the lines monsters used since the last call, in use order.
    pub(crate) fn take_monster_line_uses(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.monster_line_uses)
    }

    /// Takes the walk-over lines actors crossed since the last call, in
    /// crossing order.
    pub(crate) fn take_monster_line_crossings(&mut self) -> Vec<LineCrossing> {
        std::mem::take(&mut self.monster_line_crossings)
    }

    /// Removes an actor. A later actor may reuse its slot with a new
    /// generation; the removed identity will remain invalid.
    pub fn remove_actor(&mut self, id: ActorId) -> Option<RuntimeActor> {
        self.actors.remove(id)
    }

    /// Returns the actor matching `id`, or `None` for a stale identity.
    #[must_use]
    pub fn actor(&self, id: ActorId) -> Option<&RuntimeActor> {
        self.actors.get(id)
    }

    /// Iterates live dynamic actors in arena order.
    pub fn actors(&self) -> impl Iterator<Item = &RuntimeActor> {
        self.actors.iter()
    }

    /// Iterates, in no particular order, every actor whose box may touch a
    /// box of `radius` around `position`, and maybe some farther ones.
    /// With `blocklink_misses`, only actors whose center is in a block
    /// within `MAXRADIUS` of that box, as the original's movement checks.
    pub(crate) fn actors_near(
        &self,
        position: MapPoint,
        radius: f64,
    ) -> impl Iterator<Item = &RuntimeActor> {
        // QUIRK: as in `P_CheckPosition`. Switched by `blocklink_misses`.
        let classic = self.profile.flags.blocklink_misses;
        self.actors.near(position, radius, classic)
    }

    /// Updates an actor's map position and feet height if the destination is
    /// finite and belongs to a map sector. Collision resolution is performed
    /// by the position-query and movement operations, not this storage setter.
    pub fn set_actor_pose(
        &mut self,
        id: ActorId,
        position: MapPoint,
        feet_z: f64,
    ) -> bool {
        if !position.x.is_finite()
            || !position.y.is_finite()
            || !feet_z.is_finite()
        {
            return false;
        }
        let Some(sector_id) = self.point_sector(position).ok() else {
            return false;
        };
        let Some(sector) = self.sector(sector_id) else { return false };
        let grounded = feet_z == sector.floor_height;
        if !self.actors.set_position(id, position) {
            return false;
        }
        let Some(actor) = self.actors.get_mut(id) else { return false };
        actor.feet_z = feet_z;
        actor.grounded = grounded;
        true
    }
}
