//! Menu text: independently authored labels used when optional menu artwork
//! is unavailable, and the original prompts.

use crate::language::original_string;

pub const MAIN_ITEM_LABELS: [&str; 6] =
    ["Start Game", "Settings", "Load Game", "Save Game", "Help", "Exit"];

/// The Nightmare confirmation. Source: `NIGHTMARE`.
#[must_use]
pub fn nightmare_message() -> &'static str {
    original_string("NIGHTMARE").unwrap_or_default()
}

/// The shareware refusal of a later episode. Source: `SWSTRING`.
#[must_use]
pub fn unavailable_episode_message() -> &'static str {
    original_string("SWSTRING").unwrap_or_default()
}
