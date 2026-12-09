//! Actors crossing special lines: teleporters, and the walk-over specials
//! the sector movers start.

use super::super::{MapPoint, RuntimeLevel, SightBody};
use super::{ActorId, spawn_angle_degrees};
use crate::level::line_trace;
use crate::player::PLAYER_RADIUS;
use crate::specials::{LineAction, LineActivator};

impl RuntimeLevel {
    /// Classic `P_CrossSpecialLine` for an actor that walked or slid from
    /// `from` to its current position: a teleporter line monsters may cross
    /// teleports it from the front side, and other walk-over lines they may
    /// cross are queued for the sector movers. Returns whether it
    /// teleported.
    pub(super) fn cross_special_lines(
        &mut self,
        id: ActorId,
        from: MapPoint,
        player: Option<SightBody>,
    ) -> bool {
        let Some(to) = self.actors.get(id).map(|actor| actor.position) else {
            return false;
        };
        let crossings: Vec<_> = line_trace::crossings(self, from, to).collect();
        for crossing in crossings {
            let Some(line) = self.line(crossing.line) else { continue };
            let Some(trigger) = line.special.trigger.filter(|trigger| {
                trigger.by_classic_crossing(LineActivator::Monster)
            }) else {
                continue;
            };
            if line.special.action != LineAction::Teleport {
                self.monster_line_crossings.push(crossing);
                continue;
            }
            let tag = line.tag;
            if !trigger.repeatable {
                self.clear_line_special(crossing.line);
            }
            if crossing.from_front && self.teleport_actor(id, tag, player) {
                return true;
            }
        }
        false
    }

    /// Classic `EV_Teleport` for a monster: it lands on the floor at the
    /// teleport destination in a sector tagged `tag`, facing the
    /// destination's angle and at rest. Unlike the player, a monster never
    /// telefrags: any shootable actor or the player in the way stops it.
    fn teleport_actor(
        &mut self,
        id: ActorId,
        tag: i32,
        player: Option<SightBody>,
    ) -> bool {
        let Some(destination) = self.teleport_destination(tag) else {
            return false;
        };
        let Some(radius) = self.actors.get(id).map(|actor| actor.radius) else {
            return false;
        };
        let position = destination.position;
        let blocked = self.actors().any(|other| {
            other.id != id
                && other.is_shootable()
                && overlaps(other.position, other.radius + radius, position)
        }) || player.is_some_and(|player| {
            overlaps(player.position, PLAYER_RADIUS + radius, position)
        });
        let Some(floor) = self
            .point_sector(position)
            .ok()
            .and_then(|sector| self.sector(sector))
            .map(|sector| sector.floor_height)
        else {
            return false;
        };
        if blocked || !self.set_actor_pose(id, position, floor) {
            return false;
        }
        if let Some(actor) = self.actors.get_mut(id) {
            actor.previous_pose = (position, floor);
            actor.angle_degrees =
                spawn_angle_degrees(destination.angle_degrees);
            actor.momentum = [0.0; 3];
        }
        true
    }
}

/// Whether `point` lies within `reach` of `center` along both axes, as the
/// classic block distance test measures.
fn overlaps(center: MapPoint, reach: f64, point: MapPoint) -> bool {
    (center.x - point.x).abs() < reach && (center.y - point.y).abs() < reach
}

#[cfg(test)]
mod tests;
