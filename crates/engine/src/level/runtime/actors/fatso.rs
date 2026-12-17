//! The mancubus's volleys of two fat shots.

use super::super::{RuntimeLevel, SightBody};
use super::{ActorId, whole_degrees};
use redlink_definitions::actors::ActorClass;

/// Turn between the shots of a volley. Source: `FATSPREAD`.
const FAT_SPREAD_DEGREES: f64 = 11.25;

/// One of the three volleys of a mancubus attack.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum FatVolley {
    /// `FatAttack1`: at the target and turned left.
    First,
    /// `FatAttack2`: at the target and turned twice as far right.
    Second,
    /// `FatAttack3`: half turned to either side.
    Third,
}

impl RuntimeLevel {
    /// `FatAttack1` to `FatAttack3`: faces the target and fires two fat
    /// shots, each turned aside by its part of the spread. The first two
    /// volleys also turn the mancubus itself.
    pub(super) fn fat_attack(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
        volley: FatVolley,
    ) {
        let Some((target, _)) = self.face_target(id, player) else { return };
        let (turn, spreads) = match volley {
            FatVolley::First => (1.0, [0.0, 1.0]),
            FatVolley::Second => (-1.0, [0.0, -2.0]),
            FatVolley::Third => (0.0, [-0.5, 0.5]),
        };
        if let Some(actor) = self.actors.get_mut(id) {
            actor.angle_degrees =
                turned(actor.angle_degrees, turn * FAT_SPREAD_DEGREES);
        }
        for spread in spreads {
            let shot =
                self.spawn_missile(id, ActorClass::FatShot, target, player);
            if let Some(shot) = shot.and_then(|shot| self.actors.get_mut(shot))
            {
                let turn = spread * FAT_SPREAD_DEGREES;
                let (sin, cos) = turn.to_radians().sin_cos();
                let [x, y, _] = shot.momentum;
                shot.momentum[0] = x * cos - y * sin;
                shot.momentum[1] = x * sin + y * cos;
                shot.angle_degrees = turned(shot.angle_degrees, turn);
            }
        }
    }
}

fn turned(angle_degrees: u16, turn: f64) -> u16 {
    whole_degrees(f64::from(angle_degrees) + turn)
}

#[cfg(test)]
mod tests;
