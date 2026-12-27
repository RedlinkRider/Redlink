//! The rows of Options > Developer Tools, in builds with developer tools.

use super::{Entry, Setting};
use crate::settings::DevOption;

pub(super) const LABEL: &str = "Developer Tools";

pub(super) const ROWS: &[Entry] = &[
    Entry::Heading("This Level"),
    row("Free-Flight Camera", DevOption::FreeFlight),
    row("Freeze World", DevOption::Freeze),
    Entry::Heading(""),
    Entry::Heading("Persistent Settings"),
    row("Show Position", DevOption::ShowPosition),
    row("Show Renderer Info", DevOption::RendererInfo),
    row("Show World Tics", DevOption::ShowWorldTics),
    row("Hide Weapon", DevOption::HideWeapon),
    row("Double Escape Quits", DevOption::DoubleEscapeQuits),
];

const fn row(label: &'static str, option: DevOption) -> Entry {
    Entry::Setting(label, Setting::Dev(option))
}

pub(super) const fn description(option: DevOption) -> &'static str {
    match option {
        DevOption::FreeFlight => {
            "Fly freely through the level while the player stays behind."
        }
        DevOption::Freeze => {
            "Stops the world: monsters, missiles, sectors, lights and animations."
        }
        DevOption::ShowPosition => {
            "Shows the view's position, eye height and angle."
        }
        DevOption::RendererInfo => {
            "Shows the graphics backend, clusters and draw calls per frame."
        }
        DevOption::ShowWorldTics => {
            "Shows the level's 35 Hz simulation tic count."
        }
        DevOption::HideWeapon => "Draws the view without the weapon in hand.",
        DevOption::DoubleEscapeQuits => {
            "Pressing Escape in the open main menu quits the game."
        }
    }
}
