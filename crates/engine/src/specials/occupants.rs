//! Who stands in a moving sector: crushing them, checking that they fit and
//! carrying them along.

use super::SimulationRate;
use crate::level::{MapPoint, RuntimeActor, RuntimeLevel, RuntimeSectorId};
use crate::player::{
    PLAYER_HEIGHT, PlayerBody, PositionCheck, PositionQueryInput,
    check_position, query_position,
};

/// The small part of an occupant that moving sector planes need to observe.
///
/// Keep mover collision independent of player inventory, input, and action
/// state. Implementations may also move the occupant when a floor carries it.
pub(super) trait MoverOccupant {
    fn position(&self) -> MapPoint;

    fn feet_z(&self) -> f64;

    fn is_alive(&self) -> bool;

    fn opening(&self, level: &RuntimeLevel) -> Option<PositionCheck>;

    fn standing_height(&self) -> f64;

    fn follow_floor(&mut self, previous_floor: f64, opening: PositionCheck);

    fn take_damage(&mut self, amount: u16);
}

impl MoverOccupant for PlayerBody {
    fn position(&self) -> MapPoint {
        PlayerBody::position(*self)
    }

    fn feet_z(&self) -> f64 {
        PlayerBody::feet_z(*self)
    }

    fn is_alive(&self) -> bool {
        PlayerBody::is_alive(*self)
    }

    fn opening(&self, level: &RuntimeLevel) -> Option<PositionCheck> {
        check_position(level, self.position())
    }

    fn standing_height(&self) -> f64 {
        PLAYER_HEIGHT
    }

    fn follow_floor(&mut self, previous_floor: f64, opening: PositionCheck) {
        PlayerBody::follow_floor(self, previous_floor, opening);
    }

    fn take_damage(&mut self, amount: u16) {
        self.apply_damage_from(amount, None);
    }
}

const CRUSH_DAMAGE: u16 = 10;
const CRUSH_DAMAGE_TICS: f64 = 4.0;

pub(super) fn crusher_damage_due(
    remainder: &mut f64,
    rate: SimulationRate,
) -> bool {
    let tics = *remainder + rate.step_seconds() * 35.0;
    if tics < CRUSH_DAMAGE_TICS {
        *remainder = tics;
        false
    } else {
        *remainder = tics % CRUSH_DAMAGE_TICS;
        true
    }
}

/// Damages living occupants whose height no longer fits the moving sector.
pub(super) fn damage_crushed_occupants<O: MoverOccupant>(
    level: &mut RuntimeLevel,
    sector: RuntimeSectorId,
    occupant: Option<&mut O>,
) {
    if let Some(occupant) = occupant
        && is_occupant_crushed(level, sector, occupant)
    {
        occupant.take_damage(CRUSH_DAMAGE);
    }
    let actors: Vec<_> =
        crushed_actors(level, sector).map(RuntimeActor::id).collect();
    for actor in actors {
        level.damage_actor(actor, CRUSH_DAMAGE, None);
    }
}

pub(super) fn has_crushed_occupants<O: MoverOccupant>(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
    occupant: Option<&O>,
) -> bool {
    occupant
        .is_some_and(|occupant| is_occupant_crushed(level, sector, occupant))
        || crushed_actors(level, sector).next().is_some()
}

fn is_occupant_crushed(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
    occupant: &impl MoverOccupant,
) -> bool {
    occupant.is_alive()
        && stands_in(level, sector, occupant.position())
        && !fits_between_planes(
            level,
            sector,
            occupant.feet_z(),
            occupant.standing_height(),
        )
}

fn crushed_actors(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
) -> impl Iterator<Item = &RuntimeActor> {
    level.actors().filter(move |actor| {
        actor.is_alive()
            && stands_in(level, sector, actor.position())
            && !fits_between_planes(
                level,
                sector,
                actor.feet_z(),
                actor.height(),
            )
    })
}

/// Whether the centre of a body at `position` is in `sector`.
fn stands_in(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
    position: MapPoint,
) -> bool {
    level.point_sector(position).ok() == Some(sector)
}

fn fits_between_planes(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
    feet_z: f64,
    height: f64,
) -> bool {
    level.sector(sector).is_none_or(|sector| {
        feet_z >= sector.floor_height
            && feet_z + height <= sector.ceiling_height
    })
}

/// Whether solid actors whose bodies occupy `sector` still fit after its
/// current plane change.
pub(super) fn actors_fit_sector(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
) -> bool {
    level.actors().filter(|actor| actor.is_solid()).all(|actor| {
        if !stands_in(level, sector, actor.position()) {
            return true;
        }
        query_position(
            level,
            PositionQueryInput {
                position: actor.position(),
                feet_z: actor.feet_z(),
                radius: actor.radius(),
                height: actor.height(),
                ignore_actor: Some(actor.id()),
                missile: false,
            },
        )
        .is_some_and(|query| {
            query.geometry.fits()
                && query.geometry.ceiling_z
                    - actor.feet_z().max(query.geometry.floor_z)
                    >= actor.height()
        })
    })
}

/// Carries grounded actors standing on a floor that advanced successfully:
/// corpses and items too, as `P_ThingHeightClip` moves every thing in the
/// blockmap. Missiles and effects outside it stay.
pub(super) fn carry_actors_with_floor(
    level: &mut RuntimeLevel,
    sector: RuntimeSectorId,
    previous_floor: f64,
) {
    let Some(next_floor) = level.sector(sector).map(|state| state.floor_height)
    else {
        return;
    };
    if next_floor == previous_floor {
        return;
    }
    let ids: Vec<_> = level
        .actors()
        .filter(|actor| {
            actor.grounded()
                && actor.state().is_none_or(|state| {
                    let flags = state.definition().flags;
                    !flags.missile && !flags.no_blockmap
                })
        })
        .filter(|actor| stands_in(level, sector, actor.position()))
        .filter(|actor| actor.feet_z() == previous_floor)
        .map(|actor| (actor.id(), actor.position()))
        .collect();
    for (id, position) in ids {
        level.set_actor_pose(id, position, next_floor);
    }
}
