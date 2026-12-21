//! Who stands in a moving sector: crushing them, checking that they fit and
//! carrying them along.

use crate::clock::SimulationRate;
use crate::level::{
    ActorId, MapPoint, RuntimeActor, RuntimeLevel, RuntimeSectorId,
};
use crate::player::{
    PLAYER_HEIGHT, PLAYER_RADIUS, PlayerBody, PositionCheck,
    PositionQueryInput, check_position,
};

/// The small part of an occupant that moving sector planes need to observe.
///
/// Keep mover collision independent of player inventory, input, and action
/// state. Implementations may also move the occupant when a floor carries it.
pub(super) trait MoverOccupant {
    fn position(&self) -> MapPoint;

    fn feet_z(&self) -> f64;

    /// Zero for a body that passes through walls, which only touches the
    /// sector under its centre.
    fn radius(&self) -> f64;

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

    fn radius(&self) -> f64 {
        if self.inventory().no_clipping() { 0.0 } else { PLAYER_RADIUS }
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

/// Damages the living bodies `sector` squeezes and draws their blood.
pub(super) fn damage_crushed_occupants<O: MoverOccupant>(
    level: &mut RuntimeLevel,
    sector: RuntimeSectorId,
    occupant: Option<&mut O>,
) {
    if let Some(occupant) = occupant
        && is_occupant_crushed(level, sector, occupant)
    {
        occupant.take_damage(CRUSH_DAMAGE);
        let middle = occupant.feet_z() + occupant.standing_height() / 2.0;
        level.spawn_crush_blood(occupant.position(), middle);
    }
    let actors: Vec<_> = level
        .squeezed_actors(sector, RuntimeActor::is_shootable)
        .map(|actor| {
            let middle = actor.feet_z() + actor.height() / 2.0;
            (actor.id(), actor.position(), middle, actor.bleeds())
        })
        .collect();
    for (actor, position, middle, bleeds) in actors {
        level.damage_actor(actor, CRUSH_DAMAGE, None);
        if bleeds {
            level.spawn_crush_blood(position, middle);
        }
    }
}

pub(super) fn has_crushed_occupants<O: MoverOccupant>(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
    occupant: Option<&O>,
) -> bool {
    occupant
        .is_some_and(|occupant| is_occupant_crushed(level, sector, occupant))
        || level
            .squeezed_actors(sector, RuntimeActor::is_shootable)
            .next()
            .is_some()
}

fn is_occupant_crushed(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
    occupant: &impl MoverOccupant,
) -> bool {
    occupant.is_alive()
        && level.is_squeezed(
            sector,
            PositionQueryInput {
                position: occupant.position(),
                feet_z: occupant.feet_z(),
                radius: occupant.radius(),
                height: occupant.standing_height(),
                ignore_actor: None,
                missile: false,
            },
        )
}

/// Whether every living actor that reaches into `sector` still has room for
/// its height after a plane change. One in the air does not count where it
/// is: the ceiling pushes it down. Source: `PIT_ChangeSector`.
pub(super) fn actors_fit_sector(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
) -> bool {
    level.squeezed_actors(sector, RuntimeActor::is_shootable).next().is_none()
}

/// The actors that stand or lie on a floor and reach into `sector`: corpses
/// and items too, but no missiles or effects, which are not in the blockmap.
pub(super) fn actors_on_floor(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
) -> Vec<ActorId> {
    let on_floor = |actor: &RuntimeActor| {
        actor.grounded()
            && actor.state().is_none_or(|state| {
                let flags = state.definition().flags;
                !flags.missile && !flags.no_blockmap
            })
    };
    level
        .actors_reaching(sector, on_floor)
        .map(|(actor, _)| actor.id())
        .collect()
}

/// Puts `riders` on the highest floor each reaches, after the floor of
/// `sector` moved. Source: `P_ThingHeightClip`.
pub(super) fn carry_actors(
    level: &mut RuntimeLevel,
    sector: RuntimeSectorId,
    riders: &[ActorId],
) {
    let poses: Vec<_> = level
        .actors_reaching(sector, |actor| riders.contains(&actor.id()))
        .filter(|(actor, opening)| actor.feet_z() != opening.floor_z)
        .map(|(actor, opening)| (actor.id(), actor.position(), opening.floor_z))
        .collect();
    for (id, position, floor) in poses {
        level.set_actor_pose(id, position, floor);
    }
}
