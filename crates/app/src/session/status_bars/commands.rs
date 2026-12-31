//! What the player pressed last, for the widget of a status bar.

use std::collections::VecDeque;

use redlink_engine::TicCommand;

/// How many commands show.
const LINES: usize = 10;

/// What the player did in one tic or in several alike.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct Done {
    command: TicCommand,
    /// The slot of the weapon asked for.
    slot: Option<u8>,
}

/// The last commands, newest first, with how many tics each lasted.
#[derive(Clone, Debug, Default)]
pub(in crate::session) struct CommandHistory {
    done: VecDeque<(Done, u32)>,
    /// The slot chosen since the last tic.
    slot: Option<u8>,
}

impl CommandHistory {
    pub(in crate::session) const fn choose_slot(&mut self, slot: u8) {
        self.slot = Some(slot);
    }

    /// Adds the commands of some tics. Tics without any leave no line.
    pub(in crate::session) fn add(&mut self, commands: &[TicCommand]) {
        for &command in commands {
            let done = Done { command, slot: self.slot.take() };
            match self.done.front_mut() {
                Some((last, tics)) if *last == done => {
                    *tics = tics.saturating_add(1);
                }
                _ if done == Done::default() => {}
                _ => self.done.push_front((done, 1)),
            }
        }
        self.done.truncate(LINES);
    }

    pub(in crate::session) fn clear(&mut self) {
        *self = Self::default();
    }

    /// A line for each, in the shorthand of speedrunners: `MF` and `MB` move
    /// forward and back, `SL` and `SR` strafe, `TL` and `TR` turn, `A`
    /// attacks, `U` uses and `C` changes the weapon.
    pub(super) fn lines(&self) -> impl Iterator<Item = String> {
        self.done.iter().map(|&(Done { command, slot }, tics)| {
            let one_of = |amount: i32, [more, less]: [&str; 2]| {
                let name = if amount > 0 { more } else { less };
                (amount != 0).then(|| format!("{name}{}", amount.abs()))
            };
            let words = [
                one_of(command.forward_move.into(), ["MF", "MB"]),
                one_of(command.side_move.into(), ["SR", "SL"]),
                one_of(command.turn.into(), ["TL", "TR"]),
                command.attack.then(|| "A".to_owned()),
                command.use_action.then(|| "U".to_owned()),
                slot.map(|slot| format!("C{slot}")),
                (tics > 1).then(|| format!("X{tics}")),
            ];
            words.into_iter().flatten().collect::<Vec<_>>().join(" ")
        })
    }
}

#[cfg(test)]
mod tests;
