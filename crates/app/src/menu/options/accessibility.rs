//! The rows of Options > Accessibility.

use super::{Entry, Setting};
use crate::accessibility::AccessibilityOption as Option;

pub(super) const LABEL: &str = "Accessibility";

pub(super) const ROWS: &[Entry] = &[
    Entry::Heading("Motion"),
    row("View Bob", Option::ViewBob),
    row("Weapon Bob", Option::WeaponBob),
    Entry::Heading(""),
    Entry::Heading("Flashes"),
    row("Damage Tint", Option::DamageTint),
    row("Pickup Tint", Option::PickupTint),
    row("Flickering Lights", Option::FlickeringLights),
    row("Weapon Flash Lights the Room", Option::WeaponFlashLighting),
    row("Show Muzzle Flash", Option::WeaponFlashSprite),
    row("Invulnerability Colors", Option::InvulnerabilityColors),
    Entry::Heading(""),
    Entry::Heading("Visibility"),
    row("Brighten Dark Areas", Option::ExtraLight),
    row("Color Blind Filter", Option::ColorBlindFilter),
];

const fn row(label: &'static str, option: Option) -> Entry {
    Entry::Setting(label, Setting::Accessibility(option))
}

pub(super) const fn description(option: Option) -> &'static str {
    match option {
        Option::ViewBob => "How much the view rises and falls while moving.",
        Option::WeaponBob => "How much the weapon sways while moving.",
        Option::DamageTint => {
            "How red the view turns when hurt or fresh from a berserk pack."
        }
        Option::PickupTint => "How gold the view turns when picking things up.",
        Option::FlickeringLights => {
            "When off, rooms that flicker or strobe are drawn in a steady light."
        }
        Option::WeaponFlashLighting => {
            "Whether firing a weapon lights up the room."
        }
        Option::WeaponFlashSprite => {
            "Whether the muzzle flash itself is drawn."
        }
        Option::InvulnerabilityColors => {
            "When off, invulnerability brightens the view instead of inverting its colors."
        }
        Option::ColorBlindFilter => {
            "Shifts colors that are hard to tell apart."
        }
        Option::ExtraLight => "Brightens everything in dark rooms.",
    }
}
