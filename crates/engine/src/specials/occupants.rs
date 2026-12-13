//! Who stands in a moving sector: crushing them, checking that they fit and
//! carrying them along.

use super::SimulationRate;
use crate::level::{RuntimeLevel, RuntimeSectorId};
use crate::player::{
    PLAYER_HEIGHT, PlayerBody, PositionCheck, PositionQueryInput,
    check_position, query_position,
};

/// The small part of an occupant that moving sector planes need to observe.
///
/// Keep mover collision independent of player inventory, input, and action
/// state. Implementations may also move the occupant when a floor carries it.
pub(super) trait MoverOccupant {
    fn position(&self) -> crate::level::MapPoint;

    fn feet_z(&self) -> f64;

    fn is_alive(&self) -> bool;

    fn opening(&self, level: &RuntimeLevel) -> Option<PositionCheck>;

    fn standing_height(&self) -> f64;

    fn follow_floor(&mut self, previous_floor: f64, opening: PositionCheck);

    /// Damages the occupant, from a monster standing at `attacker` if any.
    fn take_damage(
        &mut self,
        amount: u16,
        attacker: Option<crate::level::MapPoint>,
    );

    fn health(&self) -> u16;

    /// Adds a push in map units per tic to the occupant's movement.
    fn thrust(&mut self, push: [f64; 2]);

    fn launch(&mut self, rise: f64);

    fn step_weapon(
        &mut self,
        level_tics: u32,
        random: &mut crate::random::GameplayRandom,
    ) -> Option<crate::player::WeaponAttack>;

    /// Fades the pain and pickup flashes by one tic.
    fn fade_flashes(&mut self);

    /// Applies the special of the sector stood on for one world tic. Returns
    /// whether to exit the level.
    fn sector_tic(&mut self, level: &mut RuntimeLevel) -> bool;

    fn angle_degrees(&self) -> f64;

    /// Slope of the view for shots autoaim finds no target for.
    fn aim_slope(&self) -> f64;

    /// Turns to face `angle_degrees`, as the chainsaw pulls the player.
    fn set_angle_degrees(&mut self, angle_degrees: f64);

    /// Lunges forward on the next tic, as a chainsaw hit pulls the player.
    fn lunge(&mut self);

    fn is_invisible(&self) -> bool;

    fn take_weapon_noise(&mut self) -> bool;
}

impl MoverOccupant for PlayerBody {
    fn aim_slope(&self) -> f64 {
        PlayerBody::aim_slope(self)
    }

    fn position(&self) -> crate::level::MapPoint {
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

    fn take_damage(
        &mut self,
        amount: u16,
        attacker: Option<crate::level::MapPoint>,
    ) {
        self.apply_damage_from(amount, attacker);
    }

    fn health(&self) -> u16 {
        self.inventory().health()
    }

    fn thrust(&mut self, push: [f64; 2]) {
        PlayerBody::thrust(self, push);
    }

    fn launch(&mut self, rise: f64) {
        PlayerBody::launch(self, rise);
    }

    fn step_weapon(
        &mut self,
        level_tics: u32,
        random: &mut crate::random::GameplayRandom,
    ) -> Option<crate::player::WeaponAttack> {
        PlayerBody::step_weapon(self, level_tics, random)
    }

    fn sector_tic(&mut self, level: &mut RuntimeLevel) -> bool {
        PlayerBody::sector_tic(self, level)
    }

    fn fade_flashes(&mut self) {
        if self.is_alive() {
            self.damage_count = self.damage_count.saturating_sub(1);
            self.bonus_count = self.bonus_count.saturating_sub(1);
        }
    }

    fn angle_degrees(&self) -> f64 {
        self.yaw_radians().to_degrees()
    }

    fn set_angle_degrees(&mut self, angle_degrees: f64) {
        self.set_yaw_radians(angle_degrees.to_radians());
    }

    fn lunge(&mut self) {
        Self::lunge(self);
    }

    fn is_invisible(&self) -> bool {
        self.inventory().powers().invisibility_tics() > 0
    }

    fn take_weapon_noise(&mut self) -> bool {
        PlayerBody::take_weapon_noise(self)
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
    let Some(bounds) = level.sector(sector) else { return };
    let floor = bounds.floor_height;
    let ceiling = bounds.ceiling_height;
    let clearance = ceiling - floor;
    if let Some(occupant) = occupant
        && occupant.is_alive()
        && level.point_sector(occupant.position()).ok() == Some(sector)
        && (occupant.feet_z() < floor
            || occupant.feet_z() + occupant.standing_height() > ceiling)
    {
        occupant.take_damage(CRUSH_DAMAGE, None);
    }
    let actors: Vec<_> = level
        .actors()
        .filter(|actor| {
            actor.is_alive()
                && level.point_sector(actor.position()).ok() == Some(sector)
                && (actor.feet_z() < floor
                    || actor.feet_z() + actor.height() > ceiling
                    || actor.height() > clearance)
        })
        .map(|actor| actor.id())
        .collect();
    for actor in actors {
        level.damage_actor(actor, CRUSH_DAMAGE, None);
    }
}

pub(super) fn has_crushed_occupants<O: MoverOccupant>(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
    occupant: Option<&O>,
) -> bool {
    let Some(bounds) = level.sector(sector) else { return false };
    let floor = bounds.floor_height;
    let ceiling = bounds.ceiling_height;
    let clearance = ceiling - floor;
    occupant.is_some_and(|occupant| {
        occupant.is_alive()
            && level.point_sector(occupant.position()).ok() == Some(sector)
            && (occupant.feet_z() < floor
                || occupant.feet_z() + occupant.standing_height() > ceiling)
    }) || level.actors().any(|actor| {
        actor.is_alive()
            && level.point_sector(actor.position()).ok() == Some(sector)
            && (actor.feet_z() < floor
                || actor.feet_z() + actor.height() > ceiling
                || actor.height() > clearance)
    })
}

/// Whether solid actors whose bodies occupy `sector` still fit after its
/// current plane change.
pub(super) fn actors_fit_sector(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
) -> bool {
    level.actors().filter(|actor| actor.is_solid()).all(|actor| {
        if level.point_sector(actor.position()).ok() != Some(sector) {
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
        .filter(|actor| {
            level.point_sector(actor.position()).ok() == Some(sector)
        })
        .filter(|actor| actor.feet_z() == previous_floor)
        .map(|actor| (actor.id(), actor.position()))
        .collect();
    for (id, position) in ids {
        level.set_actor_pose(id, position, next_floor);
    }
}
