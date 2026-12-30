//! Actor records: the live monsters, missiles and effects of a level, how
//! they are stored, and how they are found, added, moved and removed. What
//! they do is in the actor rules.

use super::{
    MapPoint, RuntimeLevel, RuntimeSectorId, RuntimeThing, RuntimeThingId,
    SightBody, SkillLevel,
};
use crate::level::PositionQueryInput;
use crate::things::TouchedItem;
use redlink_definitions::actors::{ActorFlags, StateLabel};
use redlink_definitions::{ActorDefinition, GameDefinitions, ThingGroups};
use serde::{Deserialize, Serialize};
use thiserror::Error;

mod arena;
mod blocklinks;
mod direction;
mod states;

pub(in crate::level::runtime) use arena::{ActorArena, SavedActors};
pub(crate) use direction::MoveDirection;
pub use states::ActorState;
pub(crate) use states::StateTic;

/// A generation-checked identity for one dynamic actor in a [`RuntimeLevel`].
///
/// Unlike [`crate::RuntimeThingId`], this identity does not encode map order and is
/// invalidated when its actor is removed. Reused arena slots receive a new
/// generation, so stale handles cannot target a later actor.
///
/// Keep the full ID and resolve it with [`RuntimeLevel::actor`] after any
/// action that may remove the actor, even within the same tic. Discard IDs
/// when replacing the level. Different levels can issue identical IDs.
#[derive(
    Clone,
    Copy,
    Debug,
    Deserialize,
    Eq,
    Hash,
    Ord,
    PartialEq,
    PartialOrd,
    Serialize,
)]
pub struct ActorId {
    slot: usize,
    generation: u32,
}

impl ActorId {
    /// Packed level-local sound origin, reserving the low half for other
    /// origins. See the [example](crate::RuntimeActor).
    #[must_use]
    pub fn sound_origin_key(self) -> u64 {
        (1 << 63) | ((self.slot as u64) << 32) | u64::from(self.generation)
    }

    /// Arena slot for diagnostics and stable ordering within one generation.
    /// See the [example](crate::RuntimeActor).
    #[must_use]
    pub const fn index(self) -> usize {
        self.slot
    }
}

/// What an actor is chasing or attacking.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ActorTarget {
    /// The player body, which is stored separately from dynamic actors.
    Player,
    /// Generation-checked identity of a dynamic actor in this runtime level.
    Actor(ActorId),
}

/// Initial collision body for a dynamic actor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RuntimeActorSpawn {
    /// Actor's horizontal position in map coordinates.
    pub position: MapPoint,
    /// Absolute height of the actor’s feet in map units.
    pub feet_z: f64,
    /// Actor collision radius in map units.
    pub radius: f64,
    /// Actor collision height in map units.
    pub height: f64,
    /// Hit points. Zero-health actors spawn dead and do not block movement.
    pub health: i32,
    /// Whether this actor blocks other occupants.
    pub solid: bool,
}

impl RuntimeActorSpawn {
    /// The body `definition` gives an actor at `position`, standing at
    /// `feet_z`.
    pub(crate) fn of(
        definition: &ActorDefinition,
        position: MapPoint,
        feet_z: f64,
        solid: bool,
    ) -> Self {
        Self {
            position,
            feet_z,
            radius: definition.radius,
            height: definition.height,
            health: definition.health,
            solid,
        }
    }
}

/// Engine-owned dynamic actor collision body and lifecycle identity.
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_engine::{MapPoint, SoundOrigin};
///
/// let mut level = room::level()?;
/// let imp = level.actors().next().ok_or("no imp")?;
/// assert_eq!(imp.type_id(), Some(3001));
/// assert_eq!(imp.map_thing().map(|thing| thing.index()), Some(1));
/// assert_eq!((imp.radius(), imp.height(), imp.health()), (20.0, 56.0, 60));
/// assert!(imp.flags().count_kill && !imp.flags().shadow);
/// assert!(imp.is_solid() && imp.is_shootable() && imp.grounded());
/// assert!(!imp.is_dropped());
/// println!("faces {} and hunts {:?}", imp.angle_degrees(), imp.target());
///
/// // The ID outlives the borrow, and later finds the actor again.
/// let id = imp.id();
/// let place = MapPoint { x: -64.0, y: 0.0 };
/// assert!(level.set_actor_pose(id, place, 0.0));
/// let imp = level.actor(id).ok_or("no imp")?;
/// assert_eq!((imp.position(), imp.feet_z()), (place, 0.0));
/// assert_eq!(imp.interpolated_pose(1.0), (place, 0.0));
/// assert_eq!(level.sound_origin_position(SoundOrigin::Actor(id)), Some(place));
///
/// assert_eq!(level.damage_actor(id, 60, None), Some(60));
/// assert!(level.actor(id).is_some_and(|imp| !imp.is_alive()));
/// assert_eq!(level.kill_totals(), (1, 1));
///
/// // After removal the ID finds nothing.
/// let removed = level.remove_actor(id).ok_or("no imp")?;
/// assert_eq!(removed.id(), id);
/// assert!(level.actor(id).is_none());
/// println!("slot {}, sound key {:#x}", id.index(), id.sound_origin_key());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct RuntimeActor {
    id: ActorId,
    position: MapPoint,
    pub(crate) feet_z: f64,
    /// Position and feet height at the start of the current tic.
    pub(crate) previous_pose: (MapPoint, f64),
    radius: f64,
    pub(crate) height: f64,
    pub(crate) health: i32,
    /// This actor's own flags. Its class gives the first ones.
    pub(crate) flags: ActorFlags,
    pub(crate) grounded: bool,
    pub(crate) map_thing: Option<RuntimeThingId>,
    pub(crate) type_id: Option<u16>,
    pub(crate) angle_degrees: u16,
    pub(crate) state: Option<ActorState>,
    pub(crate) target: Option<ActorTarget>,
    /// Whom the actor turned from, to go back to later. Source: Boom's
    /// `lastenemy`.
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) last_enemy: Option<ActorTarget>,
    /// `None` when no direction is open.
    pub(crate) move_direction: Option<MoveDirection>,
    /// Steps left before `Chase` picks a new direction.
    pub(crate) move_count: i32,
    /// Tics left before a woken monster may fire a missile attack.
    pub(crate) reaction_time: i32,
    /// Set by a missile attack so the next `Chase` moves instead.
    pub(crate) just_attacked: bool,
    /// Set by pain so the next missile range check attacks at once.
    pub(crate) just_hit: bool,
    /// `Chase` calls left before damage may switch the target. Source:
    /// `threshold`.
    pub(crate) threshold: u8,
    /// `Chase` calls left before a monster thinks about its target again.
    /// Source: MBF's `pursuecount`.
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) pursuit: u8,
    /// Map units per tic along x, y and z.
    pub(crate) momentum: [f64; 3],
    /// The player or actor that fired this missile, which it passes
    /// through.
    pub(crate) shooter: Option<ActorTarget>,
    /// Whether noise alone does not wake this monster; it must also see
    /// the player. Source: `MF_AMBUSH` from map thing flag 8.
    pub(crate) ambush: bool,
    /// Whether this is an item a killed monster dropped. Source:
    /// `MF_DROPPED`.
    pub(crate) dropped: bool,
    /// Whether this lost soul is charging. Source: `MF_SKULLFLY`.
    pub(crate) skull_fly: bool,
    /// The arch-vile's fire. Source: `tracer`.
    pub(crate) fire: Option<ActorId>,
    /// Whether this floating monster last rose or sank to fit a move, so
    /// it does not also float toward its target. Source: `MF_INFLOAT`.
    pub(crate) in_float: bool,
    /// The sector the shot that left this puff came through, whose floor
    /// and ceiling hold it.
    pub(crate) shot_sector: Option<RuntimeSectorId>,
    /// Whether this touchy thing has come to rest, so that a touch kills it.
    /// Source: MBF's `MIF_ARMED`.
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) armed: bool,
    /// Steps left that the actor backs away from its target, which it goes on
    /// facing. Source: MBF's `strafecount`.
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) backing: u8,
    /// Whether a conveyor or a pusher has just moved this actor, which then
    /// crosses any ledge. Source: MBF21's `MIF_SCROLLING`.
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) carried: bool,
    /// Whom an actor that nobody fired seeks; a missile has that in
    /// [`Self::target`]. Source: `tracer`.
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) tracer: Option<ActorTarget>,
    /// How this actor hangs over ledges, under MBF's rules.
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) balance: Balance,
}

/// Whether an actor without a will of its own tips over a ledge.
#[derive(
    Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize,
)]
pub(crate) struct Balance {
    /// Whether the actor or the floor below it has moved since it was last
    /// seen to lie safely.
    pub(crate) unsettled: bool,
    /// Whether it last tipped. Source: MBF's `MIF_FALLING`.
    pub(crate) falling: bool,
    /// How many times its pull has been halved. Source: MBF's `gear`.
    pub(crate) gear: u8,
}

/// Whether a field holds its default, which a saved game leaves out.
fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

impl RuntimeActor {
    /// This actor's body moved to `position`, for a position query that
    /// ignores the actor itself.
    pub(crate) const fn body_at(
        &self,
        position: MapPoint,
    ) -> PositionQueryInput {
        PositionQueryInput {
            position,
            feet_z: self.feet_z,
            radius: self.radius,
            height: self.height,
            ignore_actor: Some(self.id),
            missile: false,
        }
    }

    /// This actor's body, for sight checks and aiming.
    pub(crate) const fn sight_body(&self) -> SightBody {
        SightBody {
            position: self.position,
            feet_z: self.feet_z,
            height: self.height,
        }
    }

    /// This actor with another size, to ask whether it would fit. The actor
    /// in the level keeps its own.
    pub(crate) const fn resized(self, radius: f64, height: f64) -> Self {
        Self { radius, height, ..self }
    }

    /// Stable identity until this actor is removed. See the [example](Self).
    #[must_use]
    pub const fn id(&self) -> ActorId {
        self.id
    }

    /// Horizontal map position. See the [example](Self).
    #[must_use]
    pub const fn position(&self) -> MapPoint {
        self.position
    }

    /// Feet height in map units. See the [example](Self).
    #[must_use]
    pub const fn feet_z(&self) -> f64 {
        self.feet_z
    }

    /// Position and feet height between the previous tic and this one, for
    /// drawing; `alpha` 0 is the previous tic and 1 the current one.
    /// See the [example](Self).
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

    /// Collision radius in map units. See the [example](Self).
    #[must_use]
    pub const fn radius(&self) -> f64 {
        self.radius
    }

    /// Collision height in map units. See the [example](Self).
    #[must_use]
    pub const fn height(&self) -> f64 {
        self.height
    }

    /// Whom the original's `target` means: who fired a missile, or else whom
    /// the actor is after.
    pub(crate) fn owner_or_target(&self) -> Option<ActorTarget> {
        self.shooter.or(self.target)
    }

    /// Whom the original's `tracer` means: whom the actor seeks.
    pub(crate) const fn sought(&self) -> Option<ActorTarget> {
        if self.shooter.is_some() { self.target } else { self.tracer }
    }

    /// Makes the actor seek `sought`.
    pub(crate) const fn seek(&mut self, sought: Option<ActorTarget>) {
        if self.shooter.is_some() {
            self.target = sought;
        } else {
            self.tracer = sought;
        }
    }

    /// Whether this actor blocks other occupants. A dying monster blocks until
    /// its `Fall` action. See the [example](Self).
    #[must_use]
    pub const fn is_solid(&self) -> bool {
        self.flags.solid
    }

    /// Current hit points; zero means this actor is dead.
    /// See the [example](Self).
    #[must_use]
    pub const fn health(&self) -> i32 {
        self.health
    }

    /// Whether attacks can hurt this actor: a living one with the
    /// shootable flag. See the [example](Self).
    #[must_use]
    pub const fn is_shootable(&self) -> bool {
        self.health > 0 && self.flags.shootable
    }

    /// What the player gets by touching this actor, if it is an item, dropped
    /// or loose. One with states gives what it shows now. Source:
    /// `P_TouchSpecialThing`.
    pub(crate) fn pickup(&self, game: &GameDefinitions) -> Option<TouchedItem> {
        let Some(state) = self.state else {
            let item = game.static_thing(self.type_id?)?;
            let sprite = game.state(item.states.spawn)?.sprite;
            return TouchedItem::new(
                item,
                GameDefinitions::original_sprite(sprite),
            )
            .filter(|_| item.flags.special);
        };
        if !self.flags.special {
            return None;
        }
        TouchedItem::new(state.definition(), state.original_sprite())
    }

    /// This actor's own flags. Those of its class are only the first ones.
    /// See the [example](Self).
    #[must_use]
    pub const fn flags(&self) -> ActorFlags {
        self.flags
    }

    /// The groups its class is in; none without a class.
    pub(crate) fn groups(&self) -> ThingGroups {
        self.state
            .map_or_else(ThingGroups::default, |it| it.definition().groups)
    }

    /// Puts a newly spawned actor in its first state, with the flags of its
    /// class. Whether it is solid was settled when it spawned.
    pub(crate) fn begin(&mut self, state: ActorState) {
        let solid = self.flags.solid;
        self.flags = ActorFlags { solid, ..state.definition().flags };
        self.state = Some(state);
    }

    /// Takes over what the map says of `thing`: whether it waits in ambush
    /// and whether it is a friend. Source: `P_SpawnMapThing`.
    const fn follow_map_thing(&mut self, thing: &RuntimeThing) {
        self.ambush = thing.flags & super::DOOM_THING_AMBUSH != 0;
        self.flags.friend |= thing.flags & super::MBF_THING_FRIEND != 0;
    }

    /// Whether hits draw blood from this actor. Source: `MF_NOBLOOD`.
    pub(crate) const fn bleeds(&self) -> bool {
        !self.flags.no_blood
    }

    /// Whether this actor is alive. See the [example](Self).
    #[must_use]
    pub const fn is_alive(&self) -> bool {
        self.health > 0
    }

    /// Whether this actor stands on its current floor plane, or at rest on the
    /// highest floor its radius reaches. See the [example](Self).
    #[must_use]
    pub const fn grounded(&self) -> bool {
        self.grounded
    }

    /// Source map thing when spawned from a monster placement.
    /// See the [example](Self).
    #[must_use]
    pub const fn map_thing(&self) -> Option<RuntimeThingId> {
        self.map_thing
    }

    /// Doom editor number for a map-defined actor. See the [example](Self).
    #[must_use]
    pub const fn type_id(&self) -> Option<u16> {
        self.type_id
    }

    /// Facing angle in Doom map coordinates. See the [example](Self).
    #[must_use]
    pub const fn angle_degrees(&self) -> u16 {
        self.angle_degrees
    }

    /// Current state for an actor with a definition. See the
    /// [example](ActorState).
    #[must_use]
    pub const fn state(&self) -> Option<&ActorState> {
        self.state.as_ref()
    }

    /// What this actor is chasing, once it has woken. See the [example](Self).
    #[must_use]
    pub const fn target(&self) -> Option<ActorTarget> {
        self.target
    }

    /// Whether this is an item a killed monster dropped.
    /// See the [example](Self).
    #[must_use]
    pub const fn is_dropped(&self) -> bool {
        self.dropped
    }
}

/// Why a dynamic actor could not be added to a runtime level.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Error)]
pub enum ActorSpawnError {
    #[error("actor position or collision bounds are not finite and positive")]
    /// The position is non-finite or the collision dimensions are invalid.
    InvalidBounds,
    #[error("actor position is outside the runtime map")]
    /// Spawn position lies outside the runtime level's accepted bounds.
    OutsideLevel,
    #[error("actor arena has no representable slot")]
    /// Runtime level has reached its limit for dynamic actors.
    TooManyActors,
}

/// A map thing's angle rounded down to a multiple of 45 degrees, as classic
/// `P_SpawnMapThing` sets it. Maps store the angle as a signed 16-bit value.
pub(crate) fn spawn_angle_degrees(map_angle: u16) -> u16 {
    let angle = i16::from_ne_bytes(map_angle.to_ne_bytes());
    (angle / 45).rem_euclid(8).unsigned_abs() * 45
}

impl RuntimeLevel {
    /// Spawns a dynamic collision body and assigns a generation-checked ID.
    ///
    /// Dynamic actors are separate from immutable map things. The spawn
    /// position must resolve to a map sector; callers may then use the actor
    /// query APIs for movement, mover clearance and combat traces.
    ///
    /// ```
    /// use redlink_engine::{ActorSpawnError, RuntimeActorSpawn, RuntimeLevel};
    ///
    /// fn temporary_body(level: &mut RuntimeLevel, spawn: RuntimeActorSpawn) -> Result<(), ActorSpawnError> {
    ///     let before = level.actors().count();
    ///     let id = level.spawn_actor(spawn)?;
    ///     assert!(level.actor(id).is_some());
    ///     assert!(level.remove_actor(id).is_some());
    ///     assert!(level.actor(id).is_none());
    ///     assert_eq!(level.actors().count(), before);
    ///     Ok(())
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// Rejects invalid dimensions or coordinates, positions outside the
    /// level and exhaustion of the actor arena.
    pub fn spawn_actor(
        &mut self,
        spawn: RuntimeActorSpawn,
    ) -> Result<ActorId, ActorSpawnError> {
        if !spawn.position.is_finite()
            || !spawn.feet_z.is_finite()
            || !spawn.radius.is_finite()
            || spawn.radius <= 0.0
            || !spawn.height.is_finite()
            || spawn.height <= 0.0
        {
            return Err(ActorSpawnError::InvalidBounds);
        }
        let sector = self
            .sector_at(spawn.position)
            .ok_or(ActorSpawnError::OutsideLevel)?;
        let grounded = spawn.feet_z == sector.floor_height;
        self.actors.spawn(spawn, grounded, None, None, 0)
    }

    /// Spawns a [loose thing](RuntimeLevel::thing_is_loose) where the map
    /// places it, with the size the original gives it.
    pub(crate) fn spawn_loose_thing(
        &mut self,
        thing: &RuntimeThing,
        definition: &ActorDefinition,
    ) -> Result<ActorId, ActorSpawnError> {
        let sector =
            self.sector(thing.sector).ok_or(ActorSpawnError::OutsideLevel)?;
        let floor = sector.floor_height;
        let feet_z =
            definition.feet_z(floor, sector.ceiling_height, thing.height);
        let id = self.actors.spawn(
            RuntimeActorSpawn {
                position: thing.position,
                feet_z,
                radius: definition.radius,
                height: definition.height,
                health: 0,
                solid: definition.flags.solid,
            },
            feet_z == floor,
            Some(thing.id),
            Some(thing.type_id),
            spawn_angle_degrees(thing.angle_degrees),
        )?;
        // Without health it would not block.
        if let Some(actor) = self.actor_mut(id) {
            actor.flags.solid = definition.flags.solid;
        }
        self.bring_to_life(id, definition);
        if let Some(actor) = self.actor_mut(id).filter(|it| it.state.is_some())
        {
            actor.follow_map_thing(thing);
        }
        Ok(id)
    }

    /// Gives an item or a decoration the states and the health of its class if
    /// it does more than [lie still](GameDefinitions::lies_still).
    pub(crate) fn bring_to_life(
        &mut self,
        id: ActorId,
        definition: &ActorDefinition,
    ) {
        if self.definitions().lies_still(definition) {
            return;
        }
        let state = self.map_monster_state(definition);
        let reaction_time = self.first_reaction_time(definition);
        if let Some(actor) = self.actor_mut(id) {
            if let Some(state) = state {
                actor.begin(state);
                actor.reaction_time = reaction_time;
            }
            actor.health = definition.health;
        }
    }

    pub(crate) fn spawn_map_monster(
        &mut self,
        thing: &RuntimeThing,
        definition: &ActorDefinition,
    ) -> Result<ActorId, ActorSpawnError> {
        let sector =
            self.sector(thing.sector).ok_or(ActorSpawnError::OutsideLevel)?;
        let feet_z = if definition.flags.spawn_ceiling {
            sector.ceiling_height - definition.height
        } else {
            sector.floor_height + thing.height
        };
        let spawn = RuntimeActorSpawn::of(
            definition,
            thing.position,
            feet_z,
            definition.flags.solid,
        );
        if !spawn.feet_z.is_finite() {
            return Err(ActorSpawnError::InvalidBounds);
        }
        let sector = self
            .sector_at(spawn.position)
            .ok_or(ActorSpawnError::OutsideLevel)?;
        let id = self.actors.spawn(
            spawn,
            spawn.feet_z == sector.floor_height,
            Some(thing.id),
            definition.editor_number,
            spawn_angle_degrees(thing.angle_degrees),
        )?;
        let state = self.map_monster_state(definition);
        let reaction_time = self.first_reaction_time(definition);
        if let Some(actor) = self.actors.get_mut(id) {
            if let Some(state) = state {
                actor.begin(state);
                actor.reaction_time = reaction_time;
            }
            actor.follow_map_thing(thing);
        }
        Ok(id)
    }

    /// The tics a new actor waits before it may attack, none on Nightmare.
    /// Source: `P_SpawnMobj`.
    fn first_reaction_time(&self, definition: &ActorDefinition) -> i32 {
        match self.skill {
            SkillLevel::Nightmare => 0,
            _ => definition.reaction_time,
        }
    }

    /// The spawn state a map monster starts in, a random part of the way
    /// through. Source: `P_SpawnMobj`.
    fn map_monster_state(
        &mut self,
        definition: &ActorDefinition,
    ) -> Option<ActorState> {
        let mut state = ActorState::enter(
            self.definitions(),
            definition.class,
            StateLabel::Spawn,
        )?
        .with_fast_monsters(self.fast_monsters());
        state.randomize_tics(self.random.byte());
        Some(state)
    }

    /// Adds an actor with no state, map thing or target, at a position the
    /// rules have already found. `type_id` is its editor number, if any.
    pub(crate) fn add_actor(
        &mut self,
        spawn: RuntimeActorSpawn,
        grounded: bool,
        type_id: Option<u16>,
        angle_degrees: u16,
    ) -> Result<ActorId, ActorSpawnError> {
        self.actors.spawn(spawn, grounded, None, type_id, angle_degrees)
    }

    /// Removes an actor immediately. Returns `None` for a stale ID and leaves
    /// any new occupant of the slot untouched.
    /// See the [example](crate::RuntimeActor).
    pub fn remove_actor(&mut self, id: ActorId) -> Option<RuntimeActor> {
        self.actors.remove(id)
    }

    /// Returns the actor matching `id`, or `None` for a stale identity.
    /// See the [example](crate::RuntimeActor).
    #[must_use]
    pub fn actor(&self, id: ActorId) -> Option<&RuntimeActor> {
        self.actors.get(id)
    }

    /// Iterates live dynamic actors in arena order.
    /// See the [example](crate::RuntimeActor).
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

    /// Every actor that may reach into `sector`, in no particular order.
    pub(crate) fn actors_near_sector(
        &self,
        sector: RuntimeSectorId,
    ) -> impl Iterator<Item = &RuntimeActor> {
        self.sector_box(sector)
            .into_iter()
            .flat_map(|bounds| self.actors.in_box(bounds.min, bounds.max))
    }

    /// Updates an actor's map position and feet height if the destination is
    /// finite and belongs to a map sector. Collision resolution is performed by
    /// the position-query and movement operations, not this storage setter.
    /// See the [example](crate::RuntimeActor).
    pub fn set_actor_pose(
        &mut self,
        id: ActorId,
        position: MapPoint,
        feet_z: f64,
    ) -> bool {
        if !position.is_finite() || !feet_z.is_finite() {
            return false;
        }
        let Some(sector_id) = self.point_sector(position).ok() else {
            return false;
        };
        let Some(sector) = self.sector(sector_id) else { return false };
        let grounded = feet_z == sector.floor_height;
        let moves =
            self.actor(id).is_some_and(|actor| actor.position != position);
        if !self.actors.set_position(id, position) {
            return false;
        }
        let tips = self.profile.objects_tip_over_ledges();
        let Some(actor) = self.actors.get_mut(id) else { return false };
        actor.balance.unsettled |= tips && moves;
        actor.feet_z = feet_z;
        actor.grounded = grounded;
        true
    }

    /// The actor matching `id`, for the rules to change.
    pub(crate) fn actor_mut(
        &mut self,
        id: ActorId,
    ) -> Option<&mut RuntimeActor> {
        self.actors.get_mut(id)
    }

    /// Gives an actor another size and links it to the blocks it now touches.
    pub(crate) fn resize_actor(
        &mut self,
        id: ActorId,
        radius: f64,
        height: f64,
    ) {
        if let Some(actor) = self.actors.get_mut(id) {
            actor.radius = radius;
            actor.height = height;
            self.actors.relink(id);
        }
    }

    /// Takes away an actor's size, as a crushed corpse has none. It stays
    /// linked to the same blocks until it moves.
    pub(crate) fn flatten_actor(&mut self, id: ActorId) {
        if let Some(actor) = self.actors.get_mut(id) {
            actor.radius = 0.0;
            actor.height = 0.0;
        }
    }

    /// Starts the actors' tic: keeps every actor's pose for drawing between
    /// tics, and lists the actors to step. Return the list to
    /// [`Self::end_actor_tic`].
    pub(crate) fn start_actor_tic(&mut self) -> Vec<ActorId> {
        let mut ids = std::mem::take(&mut self.step_ids);
        ids.clear();
        self.any_touchy = self.actors.iter().any(|actor| actor.flags.touchy);
        self.sides.refresh(self.actors.iter());
        ids.extend(self.actors.iter().map(|actor| actor.id));
        for &id in &ids {
            if let Some(actor) = self.actors.get_mut(id) {
                actor.previous_pose = (actor.position, actor.feet_z);
            }
        }
        ids
    }

    /// Ends the actors' tic. Keeping `ids` for the next one saves an
    /// allocation each tic.
    pub(crate) fn end_actor_tic(&mut self, ids: Vec<ActorId>) {
        self.step_ids = ids;
        self.level_tics = self.level_tics.wrapping_add(1);
    }
}
