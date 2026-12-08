//! Classic noise alert: monsters that hear the player's attacks wake up.

use super::super::{MapPoint, RuntimeLevel, SightBody};
use super::ActorId;
use super::ActorTarget;

impl RuntimeLevel {
    /// Classic `P_NoiseAlert`: makes the player the sound target of every
    /// sector noise from `origin` reaches. Noise crosses two-sided lines with
    /// an opening, but no more than one line that blocks sound.
    pub(crate) fn noise_alert(&mut self, origin: MapPoint) {
        let Ok(start) = self.point_sector(origin) else { return };
        let mut neighbors = vec![Vec::new(); self.sectors.len()];
        for line in &self.lines {
            let (Some(front), Some(back)) = (line.front, line.back) else {
                continue;
            };
            let (Some(front_sector), Some(back_sector)) =
                (self.sector(front), self.sector(back))
            else {
                continue;
            };
            let open =
                front_sector.ceiling_height.min(back_sector.ceiling_height)
                    > front_sector.floor_height.max(back_sector.floor_height);
            if !line.has_two_sided_flag() || !open {
                continue;
            }
            for (from, to) in [(front, back), (back, front)] {
                if let Some(list) = neighbors.get_mut(from.0) {
                    list.push((to.0, line.blocks_sound()));
                }
            }
        }
        // Fewest sound-blocking lines crossed to reach each sector.
        let mut blocks_crossed: Vec<Option<u8>> = vec![None; neighbors.len()];
        let mut pending = vec![(start.0, 0)];
        while let Some((sector, blocks)) = pending.pop() {
            let Some(crossed) = blocks_crossed.get_mut(sector) else {
                continue;
            };
            if crossed.is_some_and(|crossed| crossed <= blocks) {
                continue;
            }
            *crossed = Some(blocks);
            for &(other, blocks_sound) in
                neighbors.get(sector).into_iter().flatten()
            {
                let blocks = blocks + u8::from(blocks_sound);
                if blocks < 2 {
                    pending.push((other, blocks));
                }
            }
        }
        for (sector, crossed) in self.sectors.iter_mut().zip(blocks_crossed) {
            if crossed.is_some() {
                sector.sound_target = Some(ActorTarget::Player);
            }
        }
    }

    /// The sound half of classic `A_Look`: targets a live player heard in
    /// the actor's sector. An ambushing actor must also see the player.
    pub(super) fn hears_player(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) -> bool {
        let (Some(player), Some(actor)) = (player, self.actors.get(id)) else {
            return false;
        };
        let heard = self
            .point_sector(actor.position)
            .ok()
            .and_then(|sector| self.sector(sector))
            .is_some_and(|sector| {
                sector.sound_target == Some(ActorTarget::Player)
            });
        if !heard
            || actor.ambush && !self.check_sight(actor.sight_body(), player)
        {
            return false;
        }
        if let Some(actor) = self.actors.get_mut(id) {
            actor.target = Some(ActorTarget::Player);
        }
        true
    }
}

#[cfg(test)]
mod tests;
