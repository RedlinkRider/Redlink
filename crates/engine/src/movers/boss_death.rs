//! What the death of a map's last boss starts.

use redlink_definitions::actors::BossDeathEffect;

use super::SectorMovers;
use crate::level::RuntimeLevel;
use crate::specials::{ExitKind, FloorAction, FloorTarget, doom};

impl SectorMovers {
    /// Starts what the death of a map's last boss does.
    pub(crate) fn start_boss_death(
        &mut self,
        level: &mut RuntimeLevel,
        effect: BossDeathEffect,
    ) {
        match effect {
            BossDeathEffect::LowerFloorToLowest { tag } => {
                let action = FloorAction::lower(FloorTarget::LowestFloor);
                let sectors = level.tagged_sectors(tag.into()).collect();
                self.start_floors(level, sectors, None, action);
            }
            BossDeathEffect::RaiseFloorByLowerTexture { tag } => {
                let action = FloorAction::raise(FloorTarget::LowerTexture);
                let sectors = level.tagged_sectors(tag.into()).collect();
                self.start_floors(level, sectors, None, action);
            }
            BossDeathEffect::OpenDoor { tag } => {
                let action = doom::keen_death_door();
                self.start_doors_by_tag(level, tag.into(), action);
            }
            BossDeathEffect::BlazeOpenDoor { tag } => {
                let action = doom::boss_death_door();
                self.start_doors_by_tag(level, tag.into(), action);
            }
            BossDeathEffect::ExitLevel => {
                self.request_exit(ExitKind::Normal);
            }
        }
    }
}
