//! Which monsters fight for the player, and which against.

use super::{ActorId, RuntimeActor};
use redlink_definitions::actors::ActorClass;

/// The living monsters of each side when the tic began. Both are empty while
/// there are no friends, so that nobody looks for any.
#[derive(Clone, Debug, Default)]
pub(crate) struct Sides {
    friends: Vec<ActorId>,
    enemies: Vec<ActorId>,
}

impl Sides {
    pub(crate) fn refresh<'a>(
        &mut self,
        actors: impl Iterator<Item = &'a RuntimeActor> + Clone,
    ) {
        let of_side = |friend: bool| {
            actors.clone().filter(move |actor| {
                actor.flags().friend == friend && is_fighter(actor)
            })
        };
        self.friends.clear();
        self.enemies.clear();
        self.friends.extend(of_side(true).map(RuntimeActor::id));
        if !self.friends.is_empty() {
            self.enemies.extend(of_side(false).map(RuntimeActor::id));
        }
    }

    /// Whether any monster fights for the player.
    pub(crate) const fn has_friends(&self) -> bool {
        !self.friends.is_empty()
    }

    /// Those on the side of `actor`, itself too.
    pub(crate) fn with(&self, actor: &RuntimeActor) -> &[ActorId] {
        if actor.flags().friend { &self.friends } else { &self.enemies }
    }

    /// Those that `actor` fights.
    pub(crate) fn against(&self, actor: &RuntimeActor) -> &[ActorId] {
        if actor.flags().friend { &self.enemies } else { &self.friends }
    }
}

/// Whether other monsters look for this one. Source: `PIT_FindTarget`.
fn is_fighter(actor: &RuntimeActor) -> bool {
    let lost_soul =
        || actor.state().is_some_and(|it| it.class() == ActorClass::LostSoul);
    actor.is_shootable() && (actor.flags().count_kill || lost_soul())
}
