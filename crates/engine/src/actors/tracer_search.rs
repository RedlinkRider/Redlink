//! How a missile finds something to seek by itself.

use super::jumps::{fixed, is_in_view};
use crate::level::{
    ActorId, ActorTarget, MapPoint, RuntimeActor, RuntimeLevel, SightBody,
};
use redlink_definitions::StateArguments;

/// How many blocks around it an actor searches unless told. Source: the MBF21
/// specification.
const USUAL_BLOCKS: i32 = 10;
/// Side of a block of the blockmap. Source: `MAPBLOCKUNITS`.
const BLOCK_SIZE: f64 = 128.0;

impl RuntimeLevel {
    /// `FindTracer`: unless actor `id` seeks something already, it now seeks
    /// what it sees nearest, by blocks of the blockmap. Source: Hexen's
    /// `P_RoughMonsterSearch`.
    pub(super) fn find_tracer(
        &mut self,
        id: ActorId,
        arguments: StateArguments,
        player: Option<SightBody>,
    ) {
        let Some(seeker) = self.actor(id) else { return };
        if seeker.sought().is_some() {
            return;
        }
        let view = fixed(arguments, 0);
        let blocks = f64::from(arguments.get(1).unwrap_or(USUAL_BLOCKS));
        let from = seeker.position();
        let mut near: Vec<_> = self
            .actors()
            .filter(|it| it.is_shootable() && it.id() != id)
            .map(|it| (ActorTarget::Actor(it.id()), it.sight_body()))
            .chain(player.map(|body| (ActorTarget::Player, body)))
            .map(|(who, body)| (blocks_between(from, body.position), who, body))
            .filter(|(away, ..)| *away <= blocks)
            .collect();
        near.sort_by(|(one, ..), (other, ..)| one.total_cmp(other));
        let found = near.into_iter().find(|&(_, who, body)| {
            self.may_seek(seeker, who)
                && is_in_view(seeker, body.position, view)
                && self.check_sight(seeker.sight_body(), body)
        });
        if let Some((_, who, _)) = found
            && let Some(seeker) = self.actor_mut(id)
        {
            seeker.seek(Some(who));
        }
    }

    /// Whether `seeker` goes for `other`: not for who fired it, nor for one on
    /// the same side that this one does not fight.
    fn may_seek(&self, seeker: &RuntimeActor, other: ActorTarget) -> bool {
        let Some(owner) = seeker.owner_or_target() else { return true };
        if owner == other {
            return false;
        }
        match owner {
            ActorTarget::Player => match other {
                ActorTarget::Player => false,
                ActorTarget::Actor(other) => !self.is_friend(other),
            },
            ActorTarget::Actor(owner) => {
                self.are_enemies(owner, other)
                    || self.actor(owner).and_then(|it| it.target) == Some(other)
            }
        }
    }
}

/// How many blocks lie between the blocks of two places, along the farther
/// axis.
fn blocks_between(one: MapPoint, other: MapPoint) -> f64 {
    let block = |at: f64| (at / BLOCK_SIZE).floor();
    let x = (block(one.x) - block(other.x)).abs();
    x.max((block(one.y) - block(other.y)).abs())
}

#[cfg(test)]
mod tests;
