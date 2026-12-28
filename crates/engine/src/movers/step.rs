//! The movers' part of a world tic.

use redlink_definitions::SoundEffect;

use super::door::DoorStatus;
use super::floor::PlaneStepResult;
use super::{SectorMovers, plane_heights, stone_move_tic};
use crate::level::{RuntimeLevel, RuntimeSectorId};
use crate::player::PlayerBody;
use crate::switches::emit_switch_sound;

impl SectorMovers {
    /// Advances the clock by `elapsed_seconds` and returns the whole tics now
    /// due, for a caller that runs them itself.
    pub(crate) fn due_tics(&mut self, elapsed_seconds: f64) -> u32 {
        self.clock.advance(elapsed_seconds)
    }

    /// Starts a world tic: remembers where every plane is, to draw between
    /// there and where the tic moves it.
    pub(crate) fn begin_tic(&mut self, level: &RuntimeLevel) {
        self.previous_planes.clear();
        self.previous_planes.extend(level.sectors().map(plane_heights));
    }

    /// Tells the monsters of `level` which ceilings and lifts move, if its
    /// rules have them watch out.
    pub(crate) fn warn_monsters(&self, level: &mut RuntimeLevel) {
        let profile = level.profile();
        if !profile.monsters_avoid_moving_ceilings()
            && !profile.monsters_stay_on_lifts()
        {
            return;
        }
        let ceilings = self
            .ceilings
            .iter()
            .filter_map(|(&id, mover)| Some((id, mover.direction()?)));
        level.moving.refresh(ceilings, self.platforms.keys().copied());
    }

    /// Scrolls every surface that does, and carries what stands on floors
    /// that do.
    pub(crate) fn scroll(
        &mut self,
        level: &mut RuntimeLevel,
        player: Option<&mut PlayerBody>,
    ) {
        self.scrollers.step(level, player, self.clock.rate());
    }

    /// Pushes what wind, currents and points push.
    pub(crate) fn push_bodies(
        &self,
        level: &mut RuntimeLevel,
        player: Option<&mut PlayerBody>,
    ) {
        self.pushers.step(level, player, self.clock.rate());
    }

    /// Moves every door, ceiling, floor, platform and elevator, and forgets
    /// those that finished.
    pub(crate) fn move_planes(
        &mut self,
        level: &mut RuntimeLevel,
        mut player: Option<&mut PlayerBody>,
    ) {
        let rate = self.clock.rate();
        self.doors.retain(|&sector, door| {
            door.step(level, sector, player.as_deref(), rate)
                == DoorStatus::Active
        });
        self.ceilings.retain(|&sector, mover| {
            mover.step(level, sector, player.as_deref_mut(), rate)
        });
        self.floors.retain(|&sector, mover| {
            let result = mover.step(level, sector, player.as_deref_mut(), rate);
            sound_moving_floor(level, sector, result);
            result != PlaneStepResult::Arrived
        });
        self.stair_chains.retain_mut(|chain| {
            chain.still_builds(|step| self.floors.contains_key(&step))
        });
        self.platforms.retain(|&sector, mover| {
            mover.step(level, sector, player.as_deref_mut(), rate)
        });
        self.elevators.retain(|&sector, mover| {
            let result = mover.step(level, sector, player.as_deref_mut(), rate);
            sound_moving_floor(level, sector, result);
            result != PlaneStepResult::Arrived
        });
    }

    /// Ends a world tic: steps the lights and switches and counts the tic.
    pub(crate) fn finish_tic(&mut self, level: &mut RuntimeLevel) {
        self.lights.step(level, self.clock.rate());
        self.switches.step(|line| {
            emit_switch_sound(level, line, SoundEffect::Switch);
        });
        self.steps = self.steps.saturating_add(1);
    }
}

/// Grinds as a floor or elevator moves and clanks as it arrives.
fn sound_moving_floor(
    level: &mut RuntimeLevel,
    sector: RuntimeSectorId,
    result: PlaneStepResult,
) {
    if stone_move_tic(level) {
        level.emit_sector_sound(sector, SoundEffect::StoneMove);
    }
    if result == PlaneStepResult::Arrived {
        level.emit_sector_sound(sector, SoundEffect::PlatformStop);
    }
}
