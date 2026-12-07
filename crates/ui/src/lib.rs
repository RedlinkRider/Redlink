//! Reusable WAD-backed screen presentation primitives.

#![forbid(unsafe_code)]

mod screen;
mod ui;

pub use screen::{ScreenFont, ScreenPicture, ScreenPictures};
pub use ui::{ScreenAnimationPhase, ScreenUi, ScreenUiBuilder, ScreenUiId};
