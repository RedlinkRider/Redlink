//! Reusable WAD-backed screen presentation primitives.

#![forbid(unsafe_code)]

mod debug_menu;
mod layout;
mod screen;
#[cfg(test)]
mod tests;
mod ui;

pub use debug_menu::{DebugMenu, DebugMenuAction, DebugMenuInput};
pub use layout::{ScreenAnchor, ScreenColumn};
pub use screen::{ScreenFont, ScreenPicture, ScreenPictures};
pub use ui::{ScreenAnimationPhase, ScreenUi, ScreenUiBuilder, ScreenUiId};
