//! The game messages at the top left of the view: which ones show, for how
//! long, and their text rows.

use std::borrow::Cow;
use std::collections::VecDeque;

use redlink_definitions::{GameDefinitions, GameMessage};

use crate::ui::{ScreenUi, ScreenUiId};

const ROWS: usize = 4;
const DURATION_SECONDS: f32 = 4.0;
const ROW_HEIGHT: f32 = 10.0;

struct QueuedMessage {
    message: GameMessage,
    remaining: f32,
    count: usize,
    text: Cow<'static, str>,
}

pub(super) struct GameMessages {
    /// Has the texts.
    game: &'static GameDefinitions,
    rows: Vec<ScreenUiId>,
    /// The messages showing and the seconds each has left, oldest first.
    queue: VecDeque<QueuedMessage>,
    /// Source: `showMessages`.
    enabled: bool,
}

impl GameMessages {
    /// Adds the hidden text rows the messages are drawn in.
    pub(super) fn add_rows(text: &mut ScreenUi) -> Vec<ScreenUiId> {
        (0..ROWS)
            .map(|row| {
                let id = text.add("", row_position(row));
                text.set_visible(id, false);
                id
            })
            .collect()
    }

    pub(super) const fn new(
        game: &'static GameDefinitions,
        rows: Vec<ScreenUiId>,
    ) -> Self {
        Self { game, rows, queue: VecDeque::new(), enabled: true }
    }

    pub(super) const fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    /// Shows `message`, in place of the oldest when every row is taken, unless
    /// messages are off.
    pub(super) fn push(&mut self, message: GameMessage) {
        if self.enabled {
            self.push_always(message);
        }
    }

    pub(super) fn push_always(&mut self, message: GameMessage) {
        if let Some(position) =
            self.queue.iter().position(|queued| queued.message == message)
            && let Some(mut queued) = self.queue.remove(position)
        {
            queued.count = queued.count.saturating_add(1);
            queued.remaining = DURATION_SECONDS;
            queued.text = Cow::Owned(format!(
                "{} (x{})",
                message.text(self.game),
                queued.count
            ));
            self.queue.push_back(queued);
            return;
        }
        if self.queue.len() == ROWS {
            self.queue.pop_front();
        }
        self.queue.push_back(QueuedMessage {
            message,
            remaining: DURATION_SECONDS,
            count: 1,
            text: message.text(self.game),
        });
    }

    /// Takes `elapsed` seconds off every message and drops those out of time.
    pub(super) fn advance(&mut self, elapsed: f32) {
        self.queue.retain_mut(|queued| {
            queued.remaining -= elapsed;
            queued.remaining > 0.0
        });
    }

    pub(super) fn place(&self, text: &mut ScreenUi) {
        for (row, &id) in self.rows.iter().enumerate() {
            let message = self.queue.get(row);
            if let Some(message) = message {
                text.set_text(id, &message.text);
                text.set_position(id, row_position(row));
            }
            text.set_visible(id, message.is_some());
        }
    }

    /// The left end of the line `skipped_lines` below the last message.
    pub(super) fn position_below(&self, skipped_lines: usize) -> [f32; 2] {
        row_position(self.queue.len() + skipped_lines)
    }

    /// Forgets the messages, and the rows of a screen text being dropped.
    pub(super) fn release(&mut self) {
        self.rows.clear();
        self.queue.clear();
    }
}

fn row_position(row: usize) -> [f32; 2] {
    [0.0, row as f32 * ROW_HEIGHT]
}

#[cfg(test)]
mod tests;
