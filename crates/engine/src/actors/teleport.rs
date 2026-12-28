//! Actors crossing special lines: teleporters, and the walk-over specials
//! the sector movers start.

use crate::level::{
    ActorId, MapPoint, PLAYER_RADIUS, RuntimeActor, RuntimeLevel, SightBody,
    SilentArrival, SoundOrigin, line_trace, query_position,
    spawn_angle_degrees,
};
use crate::specials::{Activation, LineAction, LineActivator, TeleportAction};

use super::whole_degrees;
use redlink_definitions::actors::ActorClass;

/// How far in front of a teleport destination its fog appears. Source:
/// `20*finecosine[an]` in `EV_Teleport`.
const FOG_AHEAD: f64 = 20.0;

/// Damage of a telefrag. Source: `PIT_StompThing`.
const TELEFRAG_DAMAGE: u16 = 10_000;

impl RuntimeLevel {
    /// Classic `P_CrossSpecialLine` for an actor that walked or slid from
    /// `from` to its current position: a teleporter line it may cross
    /// teleports it from the front side, and other walk-over lines it may
    /// cross are queued for the sector movers. A voodoo doll crosses as the
    /// player, anything else as a monster. Returns whether it teleported.
    pub(super) fn cross_special_lines(
        &mut self,
        id: ActorId,
        from: MapPoint,
        player: Option<SightBody>,
    ) -> bool {
        let Some(actor) = self.actor(id) else { return false };
        let to = actor.position();
        let doll = actor.is_voodoo_doll();
        let activator =
            if doll { LineActivator::Player } else { LineActivator::Monster };
        let crossings: Vec<_> =
            line_trace::body_crossings(self, from, to, actor.radius())
                .collect();
        for crossing in crossings {
            let Some(line) = self.line(crossing.line) else { continue };
            let secret = line.has_secret_flag();
            let Some(trigger) = line.special.trigger.filter(|trigger| {
                trigger.fires(Activation::Walk, activator, secret)
            }) else {
                continue;
            };
            let LineAction::Teleport(action) = line.special.action else {
                if doll {
                    self.queue_doll_line_crossing(crossing);
                } else {
                    self.queue_monster_line_crossing(crossing);
                }
                continue;
            };
            let arrived = crossing.from_front
                && self.teleport_actor(id, crossing.line, action, player);
            if !trigger.repeatable
                && (arrived || self.profile().uses_up_idle_triggers())
            {
                self.clear_line_special(crossing.line);
            }
            if arrived {
                return true;
            }
        }
        false
    }

    /// Teleports a monster or a voodoo doll as `line` asks. Off MAP30 a
    /// monster never telefrags: any shootable actor or the player in the way
    /// stops it. Returns whether it arrived.
    pub(crate) fn teleport_actor(
        &mut self,
        id: ActorId,
        line: usize,
        action: TeleportAction,
        player: Option<SightBody>,
    ) -> bool {
        let arrival = match action {
            TeleportAction::Classic => {
                return self.teleport_actor_with_fog(id, line, player);
            }
            TeleportAction::Silent => self.silent_arrival(line),
            TeleportAction::SilentLine { reversed } => {
                self.actor(id).and_then(|actor| {
                    let from = actor.position();
                    self.silent_line_arrival(line, from, reversed, false)
                })
            }
        };
        arrival.is_some_and(|arrival| {
            self.teleport_actor_silently(id, arrival, player)
        })
    }

    /// Classic `EV_Teleport`: the actor lands on the floor at the teleport
    /// destination, facing the destination's angle and at rest.
    fn teleport_actor_with_fog(
        &mut self,
        id: ActorId,
        line: usize,
        player: Option<SightBody>,
    ) -> bool {
        let Some(destination) = self
            .line(line)
            .and_then(|line| self.teleport_destination(line.tag))
        else {
            return false;
        };
        let Some(actor) = self.actor(id) else { return false };
        let (from, from_z) = (actor.position(), actor.feet_z);
        let position = destination.position;
        let Some(floor) =
            self.sector_at(position).map(|sector| sector.floor_height)
        else {
            return false;
        };
        if !self.clears_landing(id, position, player)
            || !self.set_actor_pose(id, position, floor)
        {
            return false;
        }
        let angle_degrees = spawn_angle_degrees(destination.angle_degrees);
        if let Some(actor) = self.actor_mut(id) {
            actor.previous_pose = (position, floor);
            actor.angle_degrees = angle_degrees;
            actor.momentum = [0.0; 3];
        }
        self.spawn_teleport_fogs(
            (from, from_z),
            (position, floor),
            f64::from(angle_degrees),
        );
        true
    }

    /// Moves the actor to `arrival` with its height above the floor and its
    /// momentum. Source: Boom's `EV_SilentTeleport`.
    fn teleport_actor_silently(
        &mut self,
        id: ActorId,
        arrival: SilentArrival,
        player: Option<SightBody>,
    ) -> bool {
        let Some(before) = self.actor(id).copied() else { return false };
        let Some(here) =
            query_position(self, before.body_at(before.position()))
        else {
            return false;
        };
        let feet_z = before.feet_z - here.geometry.floor_z + arrival.floor_z;
        if !self.clears_landing(id, arrival.position, player)
            || !self.set_actor_pose(id, arrival.position, feet_z)
        {
            return false;
        }
        if let Some(actor) = self.actor_mut(id) {
            let [x, y, z] = actor.momentum;
            let [x, y] = arrival.turned([x, y]);
            actor.momentum = [x, y, z];
            actor.angle_degrees = whole_degrees(
                f64::from(actor.angle_degrees)
                    + arrival.turn_radians.to_degrees(),
            );
            let (start, start_z) = before.previous_pose;
            actor.previous_pose = (
                arrival.drawn_start(before.position(), start),
                start_z + feet_z - before.feet_z,
            );
        }
        true
    }

    /// Whether actor `id` can land at `position`: nothing shootable stands
    /// there, or it telefrags what does. Source: `P_TeleportMove`, which
    /// checks no walls.
    fn clears_landing(
        &mut self,
        id: ActorId,
        position: MapPoint,
        player: Option<SightBody>,
    ) -> bool {
        let Some(radius) = self.actor(id).map(RuntimeActor::radius) else {
            return false;
        };
        self.stomps(id, position, radius, player, false)
            || !(self.actors().any(|other| {
                other.id() != id
                    && other.is_shootable()
                    && overlaps(
                        other.position(),
                        other.radius() + radius,
                        position,
                    )
            }) || player.is_some_and(|player| {
                overlaps(player.position, PLAYER_RADIUS + radius, position)
            }))
    }

    /// Classic `PIT_StompThing` for actor `id` landing at `position`: a
    /// voodoo doll anywhere, but a monster only on MAP30, kills every
    /// shootable actor and the player within reach. From MBF on, a monster
    /// does so only when it comes `from_cube`, on any map. Returns whether it
    /// did.
    pub(super) fn stomps(
        &mut self,
        id: ActorId,
        position: MapPoint,
        radius: f64,
        player: Option<SightBody>,
        from_cube: bool,
    ) -> bool {
        // QUIRK: monsters telefrag only on MAP30, as in `PIT_StompThing`.
        // Switched by `monsters_telefrag_on_map30`.
        let profile = self.profile();
        let monsters_stomp = profile.flags.monsters_telefrag_on_map30
            && if profile.only_cube_monsters_telefrag() {
                from_cube
            } else {
                self.is_map30()
            };
        let doll = self.actor(id).is_some_and(RuntimeActor::is_voodoo_doll);
        if !monsters_stomp && !doll {
            return false;
        }
        let victims: Vec<_> = self
            .actors()
            .filter(|other| {
                other.id() != id
                    && other.is_shootable()
                    && overlaps(
                        other.position(),
                        other.radius() + radius,
                        position,
                    )
            })
            .map(|other| other.id())
            .collect();
        for victim in victims {
            self.damage_by_actor(victim, TELEFRAG_DAMAGE, id, player);
        }
        if player.is_some_and(|player| {
            overlaps(player.position, PLAYER_RADIUS + radius, position)
        }) {
            self.hit_player(id, TELEFRAG_DAMAGE);
        }
        true
    }

    /// Classic `PIT_StompThing` for the player's teleport: every shootable
    /// actor within reach of a player at `position` is killed.
    pub(crate) fn telefrag_at(&mut self, position: MapPoint) {
        let victims: Vec<_> = self
            .actors()
            .filter(|other| {
                other.is_shootable()
                    && overlaps(
                        other.position(),
                        other.radius() + PLAYER_RADIUS,
                        position,
                    )
            })
            .map(|other| other.id())
            .collect();
        for id in victims {
            self.damage_by(id, TELEFRAG_DAMAGE, None, None);
        }
    }

    /// The fogs of classic `EV_Teleport`: one where the body left from and
    /// one 20 units in front of where it arrived, facing `angle_degrees`.
    pub(crate) fn spawn_teleport_fogs(
        &mut self,
        from: (MapPoint, f64),
        to: (MapPoint, f64),
        angle_degrees: f64,
    ) {
        let ahead = to.0.ahead(angle_degrees, FOG_AHEAD);
        self.spawn_teleport_fog(from.0, from.1);
        self.spawn_teleport_fog(ahead, to.1);
    }

    /// Spawns a teleport fog at `position` and `feet_z`.
    pub(super) fn spawn_teleport_fog(
        &mut self,
        position: MapPoint,
        feet_z: f64,
    ) {
        if let Some(fog) = self.spawn_rising(
            ActorClass::TeleportFog,
            position,
            feet_z,
            None,
            0.0,
            0,
        ) {
            self.emit_positioned_sound(
                SoundOrigin::Actor(fog),
                redlink_definitions::SoundEffect::Teleport,
                position,
            );
        }
    }
}

/// Whether `point` lies within `reach` of `center` along both axes, as the
/// classic block distance test measures.
fn overlaps(center: MapPoint, reach: f64, point: MapPoint) -> bool {
    (center.x - point.x).abs() < reach && (center.y - point.y).abs() < reach
}

#[cfg(test)]
mod tests;
