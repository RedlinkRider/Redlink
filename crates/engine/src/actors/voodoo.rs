//! Voodoo dolls: the bodies left at a player's earlier starts, which act for
//! the player wherever they are.

use super::damage::DamageSource;
use crate::level::{
    ActorId, ActorSpawnError, ActorState, DollHit, DoomPlayerNumber,
    RuntimeActor, RuntimeActorSpawn, RuntimeLevel, RuntimeThing,
    RuntimeThingId, SightBody, spawn_angle_degrees,
};
use redlink_definitions::actors::{ActorClass, StateLabel};

impl RuntimeActor {
    /// Whether this is a voodoo doll. Source: a body whose `player->mo` is
    /// another one.
    pub(crate) fn is_voodoo_doll(&self) -> bool {
        super::brain::is_class(self, ActorClass::DoomPlayer)
    }
}

impl RuntimeLevel {
    /// The first player's starts that leave a doll: all but the last, where
    /// the player stands. The other players' starts leave none, as nobody
    /// plays them.
    pub(crate) fn voodoo_doll_starts(&self) -> Vec<RuntimeThingId> {
        let mut starts: Vec<_> = self
            .things()
            .filter(|thing| {
                DoomPlayerNumber::from_thing_type(thing.type_id)
                    == Some(DoomPlayerNumber::One)
            })
            .map(|thing| thing.id)
            .collect();
        starts.pop();
        starts
    }

    /// Leaves a doll at the start `thing`. Source: `P_SpawnPlayer`, which
    /// `P_SpawnMapThing` calls for every start of a player.
    pub(crate) fn spawn_voodoo_doll(
        &mut self,
        thing: &RuntimeThing,
    ) -> Result<ActorId, ActorSpawnError> {
        let floor = self
            .sector(thing.sector)
            .ok_or(ActorSpawnError::OutsideLevel)?
            .floor_height;
        let game = self.definitions();
        let definition = game.actor(ActorClass::DoomPlayer);
        let id = self.spawn_actor(RuntimeActorSpawn::of(
            definition,
            thing.position,
            floor + thing.height,
            true,
        ))?;
        if let Some(doll) = self.actor_mut(id) {
            doll.map_thing = Some(thing.id);
            doll.type_id = Some(thing.type_id);
            doll.angle_degrees = spawn_angle_degrees(thing.angle_degrees);
            if let Some(state) =
                ActorState::enter(game, definition.class, StateLabel::Spawn)
            {
                doll.begin(state);
            }
        }
        Ok(id)
    }

    /// Classic `P_DamageMobj` against a doll: `source` thrusts the doll, and
    /// the player takes the damage, halved on the easiest skill.
    pub(super) fn hit_voodoo_doll(
        &mut self,
        doll: ActorId,
        amount: u16,
        source: Option<DamageSource>,
        player: Option<SightBody>,
    ) {
        let damage = self.player_damage(amount);
        let weapon = self.player_weapon();
        if let Some(source) = source.filter(|it| it.pushes(weapon)) {
            self.thrust_actor(doll, damage, source.inflictor);
        }
        let attacker = source
            .and_then(|source| self.shooter_position(source.attacker, player));
        self.queue_doll_hit(DollHit { doll, damage, attacker });
    }

    /// Shows on `doll` what its hit did to the player: pain, or death with
    /// the player, gibbed by an `overkill`.
    pub(crate) fn show_doll_hit(
        &mut self,
        doll: ActorId,
        player_alive: bool,
        overkill: bool,
    ) {
        if player_alive {
            self.enter_label(doll, StateLabel::Pain, None);
        } else if let Some(actor) = self.actor_mut(doll) {
            actor.health = 0;
            self.kill_actor(doll, overkill, None);
        }
    }
}

#[cfg(test)]
mod tests;
