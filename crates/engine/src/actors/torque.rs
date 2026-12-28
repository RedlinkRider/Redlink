//! Objects that tip over ledges they hang from: corpses, barrels, dropped
//! items and whatever else has no will of its own. Source:
//! `P_ApplyTorque` in MBF.

use super::touch::is_sentient;
use crate::level::{
    ActorId, Balance, RuntimeActor, RuntimeLevel, RuntimeLine, query_position,
};

/// The gear from which the pull is as weak as the lever arm alone makes it.
/// Source: `OVERDRIVE`.
const OVERDRIVE: i32 = 6;
/// The gear that no object passes. Source: `MAXGEAR`.
const MAX_GEAR: u8 = 22;
/// The momentum squared above which an object is held back.
const STEADY_SPEED_SQUARED: f64 = 4.0;
/// How many units of the original's fixed-point numbers make up one.
const FRACUNIT: f64 = 65536.0;

impl RuntimeLevel {
    /// Pushes actor `id` off the ledges it hangs over, if it lies still and
    /// has no will of its own. One that has not moved since it appeared stays
    /// where the map or the game put it, as in the original.
    pub(super) fn tip_over_ledge(&mut self, id: ActorId) {
        let Some(actor) = self.actor(id) else { return };
        if !actor.balance.unsettled
            || !actor.grounded
            || actor.momentum != [0.0; 3]
            || is_sentient(actor)
        {
            return;
        }
        let (push, balance) = self.pull_of_ledges(actor).unwrap_or_default();
        if let Some(actor) = self.actor_mut(id) {
            actor.momentum[0] = push[0];
            actor.momentum[1] = push[1];
            actor.balance = balance;
        }
    }

    /// The momentum the ledges below `actor` give it, and its balance then;
    /// `None` when it is not over any.
    fn pull_of_ledges(
        &self,
        actor: &RuntimeActor,
    ) -> Option<([f64; 2], Balance)> {
        if actor.flags().no_gravity {
            return None;
        }
        let query = query_position(self, actor.body_at(actor.position()))?;
        if actor.feet_z <= query.dropoff_z {
            return None;
        }
        let mut gear = actor.balance.gear;
        let mut push = [0.0; 2];
        for &index in query.contacted_lines() {
            if let Some(line) = self.line(index)
                && let Some(lever) = self.lever_arm(actor, line)
            {
                let [x, y] = pull(line, lever, &mut gear);
                push[0] += x;
                push[1] += y;
            }
        }
        let falling = push != [0.0; 2];
        let gear = if falling || actor.balance.falling {
            (gear + 1).min(MAX_GEAR)
        } else {
            0
        };
        // Only another move upsets what neither falls nor has just fallen.
        let unsettled = falling || gear > 0;
        Some((push, Balance { unsettled, falling, gear }))
    }

    /// How far the middle of `actor` is past `line`, whose other side holds
    /// it up: positive on the line's left. `None` when it does not tip there.
    fn lever_arm(
        &self,
        actor: &RuntimeActor,
        line: &RuntimeLine,
    ) -> Option<f64> {
        let (front, back) = self.line_sectors(line)?;
        let along = [line.end.x - line.start.x, line.end.y - line.start.y];
        let position = actor.position();
        let cross = along[0] * (position.y - line.start.y)
            - along[1] * (position.x - line.start.x);
        let (below, beside) =
            if cross < 0.0 { (front, back) } else { (back, front) };
        let tips = below.floor_height < actor.feet_z
            && beside.floor_height >= actor.feet_z;
        let length = along[0].hypot(along[1]);
        (tips && length > 0.0).then(|| cross / length)
    }

    /// Notes that the floor below `riders` has moved, which may upset them.
    /// Source: `P_ThingHeightClip`.
    pub(crate) fn upset_balance(&mut self, riders: &[ActorId]) {
        if !self.profile().objects_tip_over_ledges() {
            return;
        }
        for &id in riders {
            if let Some(actor) = self.actor_mut(id) {
                actor.balance.unsettled = true;
                actor.balance.restart();
            }
        }
    }
}

impl Balance {
    /// Lets an object that has stopped trying to fall try again.
    pub(super) fn restart(&mut self) {
        if self.falling && self.gear >= MAX_GEAR {
            self.gear = 0;
        }
    }
}

/// The momentum away from `line` that `lever` gives. Each gear halves it, so
/// that an object that cannot fall comes to rest; one that would move too
/// fast changes up at once.
fn pull(line: &RuntimeLine, lever: f64, gear: &mut u8) -> [f64; 2] {
    let strength =
        lever * 2.0_f64.powi(OVERDRIVE - i32::from(*gear)) / FRACUNIT;
    let mut x = -(line.end.y - line.start.y) * strength;
    let mut y = (line.end.x - line.start.x) * strength;
    let mut speed_squared = x * x + y * y;
    // QUIRK: the square is halved with the momentum, not quartered, so this
    // slows more than it has to, as in `PIT_ApplyTorque`.
    while speed_squared > STEADY_SPEED_SQUARED && *gear < MAX_GEAR {
        *gear += 1;
        x /= 2.0;
        y /= 2.0;
        speed_squared /= 2.0;
    }
    [x, y]
}

#[cfg(test)]
mod tests;
