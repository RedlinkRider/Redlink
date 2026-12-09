//! The boss brain's death: the explosions that fill its room and the exit
//! that ends the level.

use super::super::{MapPoint, RuntimeLevel};
use super::ActorId;
use redlink_definitions::actors::{ActorClass, BossDeathEffect};

/// How far behind the brain the first explosion of a scream starts.
const SCREAM_BEHIND: f64 = 196.0;
/// How far in front of the brain a scream's explosions reach.
const SCREAM_AHEAD: f64 = 320.0;
/// How far apart a scream's explosions are spaced across the room.
const SCREAM_SPACING: f64 = 8.0;
/// How far in front of the brain a scream's explosions start.
const SCREAM_DEPTH: f64 = 320.0;
/// Height above the floor where a brain explosion starts.
const EXPLOSION_HEIGHT: f64 = 128.0;
/// Sideways spread of an explosion per unit of random difference, which is
/// 2048 fixed-point units.
const EXPLOSION_SPREAD: f64 = 32.0;
/// Rise per tic of a brain explosion, from its random momentum.
const EXPLOSION_RISE_DIVISOR: f64 = 128.0;

impl RuntimeLevel {
    /// `BrainScream`: fills the room in front of the brain with explosions.
    pub(super) fn brain_scream(&mut self, id: ActorId) {
        let Some(brain) = self.actors.get(id).map(|actor| actor.position)
        else {
            return;
        };
        let mut x = brain.x - SCREAM_BEHIND;
        while x < brain.x + SCREAM_AHEAD {
            let position = MapPoint { x, y: brain.y - SCREAM_DEPTH };
            self.spawn_brain_explosion(position);
            x += SCREAM_SPACING;
        }
    }

    /// `BrainExplode`: starts the next explosion beside the one that calls
    /// it, so the explosions go on until the level ends.
    pub(super) fn brain_explode(&mut self, id: ActorId) {
        let Some(position) = self.actors.get(id).map(|actor| actor.position)
        else {
            return;
        };
        let first = f64::from(self.random.byte());
        let second = f64::from(self.random.byte());
        let x = position.x + (first - second) / EXPLOSION_SPREAD;
        self.spawn_brain_explosion(MapPoint { x, y: position.y });
    }

    /// `BrainDie`: ends the level.
    pub(super) fn brain_die(&mut self) {
        self.boss_death_effects.push(BossDeathEffect::ExitLevel);
    }

    fn spawn_brain_explosion(&mut self, position: MapPoint) {
        let feet_z = EXPLOSION_HEIGHT + 2.0 * f64::from(self.random.byte());
        let rise = f64::from(self.random.byte()) / EXPLOSION_RISE_DIVISOR;
        self.spawn_rising(
            ActorClass::BrainExplosion,
            position,
            feet_z,
            0,
            rise,
            7,
        );
    }
}

#[cfg(test)]
mod tests;
