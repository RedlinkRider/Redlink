//! Reusable WAD-backed screen presentation primitives.

#![forbid(unsafe_code)]

mod debug_menu;
mod hud;
mod layout;
mod menu;
mod screen;
#[cfg(test)]
mod tests;
mod ui;

pub use debug_menu::{DebugMenu, DebugMenuAction, DebugMenuInput};
pub use hud::{
    Expression, Face, FaceInput, HudAmmo, HudArt, HudKey, HudValues,
    SCREEN_HEIGHT, STATUS_BAR_TOP, StatusFace, hud_picture_names,
};
pub use layout::{ScreenAnchor, ScreenColumn};
pub use menu::{
    ITEM_STEP, MainMenu, MainMenuContents, MainMenuItem, MenuMessage, MenuPage,
    OptionsContents, OptionsLayout, OptionsPage, OptionsRow, Page, SkullCursor,
    append_picture, main_menu_picture_names, message_hit, row_hit,
};
pub use screen::{ScreenFont, ScreenPicture, ScreenPictures};
pub use ui::{ScreenAnimationPhase, ScreenUi, ScreenUiBuilder, ScreenUiId};
