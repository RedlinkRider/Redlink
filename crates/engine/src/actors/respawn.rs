//! Nightmare respawn for monster corpses.

use crate::level::{
    ActorId, ActorState, MapPoint, PositionQueryInput, RuntimeActor,
    RuntimeActorSpawn, RuntimeLevel, SightBody, SkillLevel, query_position,
};
use redlink_definitions::Respawning;
use redlink_definitions::actors::{Id24Flag, StateLabel};

/// Tics between a lying corpse's chances to rise.
const RESPAWN_CHECK_TICS: u32 = 32;
/// Reaction time of a monster that rose again. Source: `P_NightmareRespawn`.
const RESPAWN_REACTION_TICS: i32 = 18;

impl RuntimeLevel {
    /// Classic Nightmare respawn in `P_MobjThinker`, for an actor whose
    /// state lasts forever: a counted monster's corpse that has lain 12
    /// seconds gets a 5 in 256 chance every 32 tics to rise at its map spot,
    /// unless ID24's properties of its class say otherwise.
    /// One the map did not hold rises in MBF21 alone.
    pub(super) fn count_down_respawn(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) {
        if !self.options().respawn && self.skill() != SkillLevel::Nightmare {
            return;
        }
        let Some(corpse) = self.actor_mut(id) else { return };
        let flags = corpse.flags;
        let rises = flags.count_kill && !flags.id24.has(Id24Flag::NoRespawn);
        if corpse.is_alive() || !rises {
            return;
        }
        let Respawning { min_tics, dice } = corpse
            .state
            .map(|state| state.definition().respawning)
            .unwrap_or_default();
        corpse.move_count = corpse.move_count.saturating_add(1);
        if corpse.move_count < min_tics
            || !self.level_tics().is_multiple_of(RESPAWN_CHECK_TICS)
            || i32::from(self.random_mut().byte()) > dice
        {
            return;
        }
        self.respawn_monster(id, player);
    }

    /// Whether `body` fits at `position` and `feet_z` with no blocking line
    /// or the player in its way.
    pub(super) fn spot_is_clear(
        &self,
        body: RuntimeActor,
        position: MapPoint,
        feet_z: f64,
        player: Option<SightBody>,
    ) -> bool {
        let Some(query) = query_position(
            self,
            PositionQueryInput { feet_z, ..body.body_at(position) },
        ) else {
            return false;
        };
        let blocked_by_line = query.contacted_lines.iter().any(|&index| {
            self.line(index)
                .is_some_and(|line| line.blocks_monster(body.flags().float))
        });
        let mut at_spot = body;
        at_spot.feet_z = feet_z;
        query.fits()
            && !blocked_by_line
            && !player.is_some_and(|player| {
                self.player_in_the_way(&at_spot, position, player)
            })
    }

    /// Classic `P_NightmareRespawn`: replaces the corpse with a new monster
    /// at its map spot, unless the spot is blocked, with teleport fog on
    /// the floor at both.
    fn respawn_monster(&mut self, id: ActorId, player: Option<SightBody>) {
        let Some(corpse) = self.actor(id).copied() else { return };
        let Some(thing) =
            corpse.map_thing.and_then(|thing| self.thing(thing)).copied()
        else {
            self.respawn_where_it_died(id, player);
            return;
        };
        let Some(definition) =
            corpse.type_id.and_then(|it| self.definitions().map_actor(it))
        else {
            return;
        };
        let Some(floor_height) =
            self.sector(thing.sector).map(|sector| sector.floor_height)
        else {
            return;
        };
        let feet_z = floor_height + thing.height;
        if !self.spot_is_clear(corpse, thing.position, feet_z, player) {
            return;
        }
        let corpse_floor = self
            .sector_at(corpse.position())
            .map_or(corpse.feet_z, |sector| sector.floor_height);
        self.spawn_teleport_fog(corpse.position(), corpse_floor);
        self.spawn_teleport_fog(thing.position, floor_height);
        self.remove_actor(id);
        if let Ok(monster) = self.spawn_map_monster(&thing, definition)
            && let Some(monster) = self.actor_mut(monster)
        {
            monster.reaction_time = RESPAWN_REACTION_TICS;
            monster.flags.friend = corpse.flags().friend;
        }
    }

    /// Replaces the corpse of a monster that the map did not hold, such as one
    /// out of a boss cube, with a new one in the same place, if MBF21's rules
    /// are in use. Source: `comp_respawn`.
    fn respawn_where_it_died(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) {
        if !self.profile().spawned_monsters_respawn() {
            return;
        }
        let Some(corpse) = self.actor(id).copied() else { return };
        let Some(class) = corpse.state.map(|state| state.class()) else {
            return;
        };
        let place = corpse.position();
        let Some(floor) = self.sector_at(place).map(|it| it.floor_height)
        else {
            return;
        };
        if !self.spot_is_clear(corpse, place, floor, player) {
            return;
        }
        let game = self.definitions();
        let solid = game.actor(class).flags.solid;
        let spawn =
            RuntimeActorSpawn::of(game.actor(class), place, floor, solid);
        self.spawn_teleport_fog(place, floor);
        self.spawn_teleport_fog(place, floor);
        self.remove_actor(id);
        let state = ActorState::enter(game, class, StateLabel::Spawn)
            .map(|state| state.with_fast_monsters(self.fast_monsters()));
        if let (Ok(monster), Some(state)) = (self.spawn_actor(spawn), state)
            && let Some(monster) = self.actor_mut(monster)
        {
            monster.begin(state);
            monster.reaction_time = RESPAWN_REACTION_TICS;
            monster.flags.friend = corpse.flags().friend;
        }
    }
}

#[cfg(test)]
mod tests;
