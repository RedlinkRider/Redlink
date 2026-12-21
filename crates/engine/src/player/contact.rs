//! Which way a solid thing or actor pushes the player that touches it.

use super::{PlayerVector, offset_between};
use crate::level::{
    ActorId, MapPoint, PLAYER_HEIGHT, PLAYER_RADIUS, PositionQueryInput,
    RuntimeLevel, overlapping_solid_thing, query_position,
};

/// Unit direction from an overlapping solid map Thing toward the attempted
/// player position. Its square bounds come from the Doom object definition.
pub(super) fn blocking_thing_normal(
    level: &RuntimeLevel,
    position: MapPoint,
    feet_z: f64,
    displacement: PlayerVector,
) -> Option<PlayerVector> {
    let thing = overlapping_solid_thing(
        level,
        position,
        feet_z,
        PLAYER_RADIUS,
        PLAYER_HEIGHT,
        false,
    )?;
    let offset = offset_between(thing, position);
    if offset.length() > 0.0 {
        return Some(square_normal(offset));
    }
    let displacement_length = displacement.length();
    Some(if displacement_length > 0.0 {
        displacement.scale(-1.0 / displacement_length)
    } else {
        PlayerVector::ZERO
    })
}

/// Unit direction away from an overlapping solid dynamic actor.
pub(super) fn blocking_actor_normal(
    level: &RuntimeLevel,
    position: MapPoint,
    feet_z: f64,
    displacement: PlayerVector,
    ignore: Option<ActorId>,
) -> Option<PlayerVector> {
    let query = query_position(
        level,
        PositionQueryInput {
            position,
            feet_z,
            radius: PLAYER_RADIUS,
            height: PLAYER_HEIGHT,
            ignore_actor: ignore,
            missile: false,
        },
    )?;
    let id = query.blocking_actor?;
    let actor = level.actor(id)?;
    let offset = offset_between(actor.position(), position);
    if offset.length() > 0.0 {
        Some(square_normal(offset))
    } else {
        let length = displacement.length();
        Some(if length > 0.0 {
            displacement.scale(-1.0 / length)
        } else {
            PlayerVector { x: 1.0, y: 0.0 }
        })
    }
}

/// The axis-aligned unit direction of `offset`'s larger component: the side
/// of a square body that was hit.
pub(super) fn square_normal(offset: PlayerVector) -> PlayerVector {
    if offset.x.abs() >= offset.y.abs() {
        PlayerVector { x: offset.x.signum(), y: 0.0 }
    } else {
        PlayerVector { x: 0.0, y: offset.y.signum() }
    }
}
