//! Friendly monsters: they fight other monsters for the player, and stay with
//! the player otherwise. Source: `P_LookForMonsters` and `P_LookForPlayers` in
//! MBF. Unlike there, a friend never turns on the player or another friend
//! that hits it, as in Helion.

use super::actions::notices;
use super::attack::{MISSILE_RANGE, ShotPath, angle_between};
use crate::level::{
    ActorId, ActorTarget, ActorTracePoint, MapPoint, PLAYER_RADIUS,
    RuntimeActor, RuntimeLevel, SightBody, approx_distance,
    hitscan_thing_fraction,
};
use redlink_definitions::actors::StateLabel;

/// How near a friend comes to the one it follows. Source: `distfriend`.
const FRIEND_DISTANCE: f64 = 128.0;
/// `Chase` calls between two thoughts about the target. Source:
/// `BASETHRESHOLD`.
const PURSUIT_CALLS: u8 = 100;
/// How many blocks of the blockmap around it a monster searches first.
const NEAR_BLOCKS: i32 = 4;
/// Side of a block of the blockmap. Source: `MAPBLOCKUNITS`.
const BLOCK_SIZE: f64 = 128.0;
/// The random byte above which a monster leaves an enemy to the healthy
/// friend that fights it.
const LEAVE_TO_FRIEND_ROLL: u8 = 100;

impl RuntimeLevel {
    pub(super) fn is_friend(&self, id: ActorId) -> bool {
        self.actor(id).is_some_and(|actor| actor.flags().friend)
    }

    /// Puts actor `id` on the side of who spawned or raised it, whatever its
    /// class says.
    pub(super) fn set_friend(&mut self, id: ActorId, friend: bool) {
        if let Some(actor) = self.actor_mut(id) {
            actor.flags.friend = friend;
        }
    }

    /// Whether the player's aim may land on friends, for each try: first it
    /// may not. Source: the `mask` of `P_AimLineAttack` in MBF.
    pub(super) const fn aim_tries(&self) -> &'static [bool] {
        if self.sides.has_friends() { &[false, true] } else { &[true] }
    }

    /// Whether actor `id` and `other` are both on the player's side.
    pub(super) fn are_friends(&self, id: ActorId, other: ActorTarget) -> bool {
        self.is_friend(id)
            && match other {
                ActorTarget::Player => true,
                ActorTarget::Actor(other) => self.is_friend(other),
            }
    }

    /// Whether the target of `actor` is a friend, which it only follows.
    pub(super) fn follows_friend(&self, actor: &RuntimeActor) -> bool {
        actor.target.is_some_and(|target| self.are_friends(actor.id(), target))
    }

    /// Finds actor `id` a target it sees, all around or only before it. An
    /// enemy looks for the player first and a friend for enemies; without
    /// any, the friend goes back to the player. Source: `P_LookForTargets`.
    pub(super) fn look_for_target(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
        all_around: bool,
    ) -> bool {
        if self.is_friend(id) {
            self.look_for_monster(id, all_around)
                || self.return_to_player(id, player)
        } else {
            self.look_for_player(id, player, all_around)
                || self.look_for_monster(id, all_around)
        }
    }

    /// Lets friend `id` follow the player, seen or not.
    fn return_to_player(
        &mut self,
        id: ActorId,
        player: Option<SightBody>,
    ) -> bool {
        let Some(actor) = self.actor_mut(id).filter(|_| player.is_some())
        else {
            return false;
        };
        actor.target = Some(ActorTarget::Player);
        actor.just_hit = false;
        true
    }

    /// Targets a monster of the other side: the first it sees in the blocks
    /// around it, the nearest blocks first, or else among some of all others.
    /// Source: `P_LookForMonsters`.
    fn look_for_monster(&mut self, id: ActorId, all_around: bool) -> bool {
        let Some(actor) = self.actor(id) else { return false };
        let others = self.sides.against(actor);
        if others.is_empty() {
            return false;
        }
        let block = |at: MapPoint| {
            ((at.x / BLOCK_SIZE).floor(), (at.y / BLOCK_SIZE).floor())
        };
        let (x, y) = block(actor.position());
        let mut near: Vec<(f64, ActorId)> = others
            .iter()
            .filter_map(|&other| {
                let (other_x, other_y) = block(self.actor(other)?.position());
                let away = (other_x - x).abs().max((other_y - y).abs());
                (away <= f64::from(NEAR_BLOCKS)).then_some((away, other))
            })
            .collect();
        near.sort_by(|(one, _), (other, _)| one.total_cmp(other));
        let mut searched: Vec<_> =
            near.into_iter().map(|(_, other)| other).collect();
        // The original goes on where the last search ended.
        let others = others.to_vec();
        let some = usize::from(self.random_mut().byte() & 31) + 15;
        let first = usize::from(self.random_mut().byte()) * others.len() / 256;
        searched.extend(others.iter().cycle().skip(first).take(some));
        searched
            .into_iter()
            .any(|other| self.targets_monster(id, other, all_around))
    }

    /// Whether actor `id` sees the living monster `other` and makes it its
    /// target. Often it leaves one to a healthy friend that fights it alone.
    /// Source: `PIT_FindTarget`.
    fn targets_monster(
        &mut self,
        id: ActorId,
        other: ActorId,
        all_around: bool,
    ) -> bool {
        let Some(enemy) = self.actor(other).filter(|it| it.is_shootable())
        else {
            return false;
        };
        let in_duel = match enemy.target {
            Some(ActorTarget::Actor(rival)) => {
                self.actor(rival).is_some_and(|rival| {
                    rival.target == Some(ActorTarget::Actor(other))
                        && rival.flags().friend != enemy.flags().friend
                        && is_healthy(rival)
                })
            }
            _ => false,
        };
        if in_duel && self.random_mut().byte() > LEAVE_TO_FRIEND_ROLL {
            return false;
        }
        let (Some(actor), Some(enemy)) = (self.actor(id), self.actor(other))
        else {
            return false;
        };
        let noticed = all_around
            || notices(actor.position(), actor.angle_degrees, enemy.position());
        if !noticed || !self.check_sight(actor.sight_body(), enemy.sight_body())
        {
            return false;
        }
        if let Some(actor) = self.actor_mut(id) {
            actor.target = Some(ActorTarget::Actor(other));
        }
        true
    }

    /// Whether friend `id` turns from its `target` to another. From time to
    /// time it looks for a new one, unless it sees an enemy that it fights. If
    /// it only bites and has not lately, it goes back to the player. Source:
    /// `A_Chase` in MBF.
    pub(super) fn friend_changes_target(
        &mut self,
        id: ActorId,
        target: SightBody,
        player: Option<SightBody>,
    ) -> bool {
        let Some(actor) = self.actor(id) else { return false };
        if !actor.flags().friend || actor.threshold != 0 {
            return false;
        }
        let fights = !self.follows_friend(actor)
            && self.check_sight(actor.sight_body(), target);
        let only_bites =
            !actor.state().is_some_and(|it| it.has(StateLabel::Missile));
        let Some(actor) = self.actor_mut(id) else { return false };
        if actor.pursuit > 0 {
            actor.pursuit -= 1;
            return false;
        }
        actor.pursuit = PURSUIT_CALLS;
        if !fights && self.look_for_target(id, player, true) {
            return true;
        }
        let Some(actor) = self.actor_mut(id) else { return false };
        only_bites
            && !std::mem::take(&mut actor.just_hit)
            && self.return_to_player(id, player)
    }

    /// Notes that friend `id`, if it only bites, has just done so, and will
    /// not leave its target yet.
    pub(super) fn remember_bite(&mut self, id: ActorId) {
        if let Some(actor) = self.actor_mut(id)
            && actor.flags().friend
            && !actor.state().is_some_and(|it| it.has(StateLabel::Missile))
        {
            actor.just_hit = true;
        }
    }

    /// Where actor `id` walks to instead of `target`: a friend that is too
    /// near to the one it follows turns away. Source: `P_NewChaseDir` in MBF.
    pub(super) fn friend_keeps_distance(
        &self,
        id: ActorId,
        target: MapPoint,
    ) -> MapPoint {
        let Some(actor) = self.actor(id).filter(|it| self.follows_friend(it))
        else {
            return target;
        };
        let from = actor.position();
        let (dx, dy) = (target.x - from.x, target.y - from.y);
        if approx_distance(dx, dy) >= FRIEND_DISTANCE {
            return target;
        }
        MapPoint { x: from.x - dx, y: from.y - dy }
    }

    /// Whether friend `id` would hit another friend or the player on the way
    /// to its `target`. Source: `P_HitFriend`.
    pub(super) fn friend_in_the_way(
        &self,
        id: ActorId,
        target: SightBody,
        player: Option<SightBody>,
    ) -> bool {
        let Some(actor) = self.actor(id).filter(|it| it.flags().friend) else {
            return false;
        };
        let from = actor.position();
        let distance = (target.position.x - from.x)
            .hypot(target.position.y - from.y)
            .min(MISSILE_RANGE);
        let start = ActorTracePoint { position: from, z: actor.shot_z() };
        let angle = angle_between(from, target.position);
        let slope = self.aim_slope(id, target);
        let path = ShotPath::new(start, angle, slope, distance);
        let first = self.first_shootable(path, Some(id), 1.0);
        let player = player.and_then(|player| {
            let feet =
                ActorTracePoint { position: player.position, z: player.feet_z };
            hitscan_thing_fraction(
                start,
                path.end,
                feet,
                PLAYER_RADIUS,
                player.height,
                self.profile().flags.hitscan_thing_diagonal,
            )
        });
        if player.is_some_and(|player| {
            first.as_ref().is_none_or(|first| player < first.fraction)
        }) {
            return true;
        }
        first.is_some_and(|hit| {
            actor.target != Some(ActorTarget::Actor(hit.actor))
                && self.is_friend(hit.actor)
        })
    }
}

/// Whether `actor` has at least half of its first health.
fn is_healthy(actor: &RuntimeActor) -> bool {
    let full = actor.state().map_or(0, |it| it.definition().health);
    actor.health().saturating_mul(2) >= full
}

#[cfg(test)]
mod tests;
