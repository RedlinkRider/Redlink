//! Voodoo dolls: the bodies left at a player's earlier starts, which act for
//! the player wherever they are.

use crate::level::{
    ActorId, ActorSpawnError, ActorState, DoomPlayerNumber, RuntimeActor,
    RuntimeActorSpawn, RuntimeLevel, RuntimeThing, RuntimeThingId,
    spawn_angle_degrees,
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
        let definition = ActorClass::DoomPlayer.definition();
        let id = self.spawn_actor(RuntimeActorSpawn {
            position: thing.position,
            feet_z: floor + thing.height,
            radius: f64::from(definition.radius),
            height: f64::from(definition.height),
            health: definition.health,
            solid: true,
        })?;
        if let Some(doll) = self.actor_mut(id) {
            doll.map_thing = Some(thing.id);
            doll.type_id = Some(thing.type_id);
            doll.angle_degrees = spawn_angle_degrees(thing.angle_degrees);
            doll.state = ActorState::enter(definition, StateLabel::Spawn, 0);
        }
        Ok(id)
    }
}

#[cfg(test)]
mod tests;
