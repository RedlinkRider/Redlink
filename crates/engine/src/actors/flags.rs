//! The flags of a single actor as the numbers that patches know them by.

use crate::level::{ActorId, RuntimeActor, RuntimeLevel};
use redlink_definitions::StateArguments;
use redlink_definitions::actors::{ActorFlags, Mbf21Flags};

/// The bits of the original's flags that an actor has in fields of its own.
/// Source: `mobjflag_t`.
const AMBUSH: u32 = 0x20;
const JUST_HIT: u32 = 0x40;
const JUST_ATTACKED: u32 = 0x80;
const DROPPED: u32 = 0x2_0000;
const CORPSE: u32 = 0x10_0000;
const IN_FLOAT: u32 = 0x20_0000;
const SKULL_FLY: u32 = 0x100_0000;

/// The original's flags, and MBF21's.
#[derive(Clone, Copy)]
pub(super) struct FlagWords {
    original: u32,
    mbf21: u32,
}

impl FlagWords {
    /// The two arguments from `first` on. One that is left out has none.
    pub(super) fn from_arguments(
        arguments: StateArguments,
        first: usize,
    ) -> Self {
        let word =
            |index| arguments.get(index).unwrap_or_default().cast_unsigned();
        Self { original: word(first), mbf21: word(first + 1) }
    }

    fn of(actor: &RuntimeActor) -> Self {
        let own = [
            (AMBUSH, actor.ambush),
            (JUST_HIT, actor.just_hit),
            (JUST_ATTACKED, actor.just_attacked),
            (DROPPED, actor.dropped),
            (CORPSE, actor.health <= 0),
            (IN_FLOAT, actor.in_float),
            (SKULL_FLY, actor.skull_fly),
        ];
        let original = own
            .into_iter()
            .filter(|&(_, set)| set)
            .fold(actor.flags().bits(), |bits, (bit, _)| bits | bit);
        Self { original, mbf21: actor.flags().mbf21.bits() }
    }
}

impl RuntimeLevel {
    /// Whether actor `id` has all of `flags`.
    pub(super) fn has_flags(&self, id: ActorId, flags: FlagWords) -> bool {
        self.actor(id).map(FlagWords::of).is_some_and(|own| {
            own.original & flags.original == flags.original
                && own.mbf21 & flags.mbf21 == flags.mbf21
        })
    }

    /// Sets `flags` of actor `id`, or clears them. Those that Redlink has no
    /// use for, and the one that says it is dead, stay as they are.
    pub(super) fn change_flags(
        &mut self,
        id: ActorId,
        flags: FlagWords,
        set: bool,
    ) {
        let Some(actor) = self.actor_mut(id) else { return };
        let own = FlagWords::of(actor);
        let change =
            |old: u32, bits: u32| if set { old | bits } else { old & !bits };
        let original = change(own.original, flags.original);
        let mbf21 = change(own.mbf21, flags.mbf21);
        actor.flags = ActorFlags {
            mbf21: Mbf21Flags::from_bits(mbf21),
            ..actor.flags.with_bits(original)
        };
        actor.ambush = original & AMBUSH != 0;
        actor.just_hit = original & JUST_HIT != 0;
        actor.just_attacked = original & JUST_ATTACKED != 0;
        actor.dropped = original & DROPPED != 0;
        actor.in_float = original & IN_FLOAT != 0;
        actor.skull_fly = original & SKULL_FLY != 0;
    }
}

#[cfg(test)]
mod tests;
