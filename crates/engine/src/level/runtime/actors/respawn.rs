//! Nightmare respawn for monster corpses.

use super::super::MapPoint;
use super::super::{RuntimeLevel, SightBody, SkillLevel};
use super::chase::{BLOCK_MONSTERS, overlaps_player};
use super::{ActorId, RuntimeActor};
use crate::player::{PositionQueryInput, query_position};

/// Tics a corpse lies before it may rise. Source: `12*TICRATE` in
/// `P_MobjThinker`.
const RESPAWN_DELAY_TICS: i16 = 12 * 35;
/// Tics between a lying corpse's chances to rise.
const RESPAWN_CHECK_TICS: u32 = 32;
/// A corpse rises when the random byte is at most this, 5 in 256.
const RESPAWN_CHANCE: u8 = 4;
/// Reaction time of a monster that rose again. Source: `P_NightmareRespawn`.
const RESPAWN_REACTION_TICS: u8 = 18;

impl RuntimeLevel {
    /// Classic Nightmare respawn in `P_MobjThinker`, for an actor whose
    /// state lasts forever: a counted monster's corpse that has lain 12
    /// seconds gets a 5 in 256 chance every 32 tics to rise at its map spot.
    pub(super) fn count_down_respawn(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) {
        if !self.respawn && self.skill != SkillLevel::Nightmare {
            return;
        }
        let Some(corpse) = self.actors.get_mut(id) else { return };
        let counted = corpse
            .state
            .is_some_and(|state| state.definition().flags.count_kill);
        if corpse.is_alive() || !counted {
            return;
        }
        corpse.move_count = corpse.move_count.saturating_add(1);
        if corpse.move_count < RESPAWN_DELAY_TICS
            || !self.level_tics.is_multiple_of(RESPAWN_CHECK_TICS)
            || self.random.byte() > RESPAWN_CHANCE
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
            PositionQueryInput {
                position,
                feet_z,
                radius: body.radius,
                height: body.height,
                ignore_actor: Some(body.id),
                missile: false,
            },
        ) else {
            return false;
        };
        let blocked_by_line = query.contacted_lines.iter().any(|&index| {
            self.line(index)
                .is_some_and(|line| line.flags & BLOCK_MONSTERS != 0)
        });
        let at_spot = RuntimeActor { feet_z, ..body };
        query.fits()
            && !blocked_by_line
            && !player.is_some_and(|player| {
                overlaps_player(&at_spot, position, player)
            })
    }

    /// Classic `P_NightmareRespawn`: replaces the corpse with a new monster
    /// at its map spot, unless the spot is blocked, with teleport fog on
    /// the floor at both.
    fn respawn_monster(&mut self, id: ActorId, player: Option<SightBody>) {
        let Some(corpse) = self.actors.get(id).copied() else { return };
        let Some(thing) =
            corpse.map_thing.and_then(|thing| self.thing(thing)).copied()
        else {
            return;
        };
        let Some(definition) =
            corpse.type_id.and_then(crate::doom_monster_definition)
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
            .point_sector(corpse.position)
            .ok()
            .and_then(|sector| self.sector(sector))
            .map_or(corpse.feet_z, |sector| sector.floor_height);
        self.spawn_teleport_fog(corpse.position, corpse_floor);
        self.spawn_teleport_fog(thing.position, floor_height);
        self.actors.remove(id);
        if let Ok(monster) = self.spawn_map_monster(&thing, definition)
            && let Some(monster) = self.actors.get_mut(monster)
        {
            monster.reaction_time = RESPAWN_REACTION_TICS;
        }
    }
}

#[cfg(test)]
mod tests;
