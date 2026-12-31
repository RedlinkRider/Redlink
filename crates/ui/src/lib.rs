//! Reusable WAD-backed screen presentation primitives.

#![forbid(unsafe_code)]

mod debug_menu;
mod hud;
mod layout;
mod menu;
mod screen;
mod status_bar;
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
    ClassicOptionsContents, ClassicOptionsPage, ClassicOptionsRows, EpisodeRow,
    MainMenu, MainMenuContents, MainMenuItem, MenuMessage, MenuPage,
    MessageText, OptionsContents, OptionsLayout, OptionsPage, OptionsRow,
    SkullCursor, Thermometer, main_menu_picture_names, message_hit,
};
pub use screen::{FittedText, ScreenFont, ScreenPicture, ScreenPictures};
pub use status_bar::{
    StatusBarAmmo, StatusBarArt, StatusBarCarousel, StatusBarCount,
    StatusBarIcon, StatusBarMinimap, StatusBarPart, StatusBarPictures,
    StatusBarPower, StatusBarScene, StatusBarTitles, StatusBarValues,
    StatusBarWeapon,
};
pub use ui::{ScreenAnimationPhase, ScreenUi, ScreenUiBuilder, ScreenUiId};
