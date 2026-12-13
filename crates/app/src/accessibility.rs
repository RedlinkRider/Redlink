//! Accessibility preferences. They change only what is drawn, never the game.

use redlink_engine::{PlayerBody, TintStrength};
use redlink_render::ColorBlindFilter;

/// The steps a percentage changes by.
const PERCENT_STEP: u8 = 10;
/// The most light steps [`Accessibility::extra_light`] adds, half the range of
/// sector lights.
pub(crate) const MAX_EXTRA_LIGHT: u8 = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AccessibilityOption {
    ViewBob,
    WeaponBob,
    DamageTint,
    PickupTint,
    FlickeringLights,
    WeaponFlashLighting,
    WeaponFlashSprite,
    InvulnerabilityColors,
    ExtraLight,
    ColorBlindFilter,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Accessibility {
    /// How much the view bobs while moving, in percent.
    pub view_bob: u8,
    /// How much the weapon bobs while moving, in percent.
    pub weapon_bob: u8,
    /// Strength of the red tint of damage and berserk, in percent.
    pub damage_tint: u8,
    /// Strength of the gold tint of pickups, in percent.
    pub pickup_tint: u8,
    /// Whether flickering sectors are drawn in their changing light, not in
    /// a steady one.
    pub flickering_lights: bool,
    /// Whether the player's muzzle flash lights the view up.
    pub weapon_flash_lighting: bool,
    /// Whether the player's muzzle flash picture is drawn.
    pub weapon_flash_sprite: bool,
    /// Light steps added to everything in the view.
    pub extra_light: u8,
    /// Whether invulnerability turns the view into inverse greys.
    pub invulnerability_colors: bool,
    pub color_blind_filter: ColorBlindFilter,
}

impl Default for Accessibility {
    fn default() -> Self {
        Self {
            view_bob: 100,
            weapon_bob: 100,
            damage_tint: 100,
            pickup_tint: 100,
            flickering_lights: true,
            weapon_flash_lighting: true,
            weapon_flash_sprite: true,
            extra_light: 0,
            invulnerability_colors: true,
            color_blind_filter: ColorBlindFilter::Off,
        }
    }
}

impl Accessibility {
    pub(crate) fn view_bob_scale(self) -> f64 {
        fraction(self.view_bob)
    }

    pub(crate) fn weapon_bob_scale(self) -> f64 {
        fraction(self.weapon_bob)
    }

    pub(crate) fn tint_strength(self) -> TintStrength {
        TintStrength {
            damage: fraction(self.damage_tint),
            pickup: fraction(self.pickup_tint),
        }
    }

    /// Light steps to draw the view with while the weapon's flash adds
    /// `weapon_flash`.
    pub(crate) fn light_steps(self, weapon_flash: u8) -> i32 {
        let flash = if self.weapon_flash_lighting { weapon_flash } else { 0 };
        i32::from(self.extra_light) + i32::from(flash)
    }

    /// The colormap row `player`'s whole view is drawn with, if any.
    pub(crate) fn fixed_colormap(self, player: &PlayerBody) -> Option<u8> {
        if self.invulnerability_colors {
            player.fixed_colormap()
        } else {
            player.fixed_colormap_without_inverse()
        }
    }

    /// Moves `option` one step up or down, stopping at either end; up turns
    /// a switch on. The filters wrap around.
    pub(crate) fn change(
        &mut self,
        option: AccessibilityOption,
        increase: bool,
    ) {
        use AccessibilityOption as Option;
        let (number, step, most) = match option {
            Option::ViewBob => (&mut self.view_bob, PERCENT_STEP, 100),
            Option::WeaponBob => (&mut self.weapon_bob, PERCENT_STEP, 100),
            Option::DamageTint => (&mut self.damage_tint, PERCENT_STEP, 100),
            Option::PickupTint => (&mut self.pickup_tint, PERCENT_STEP, 100),
            Option::ExtraLight => (&mut self.extra_light, 1, MAX_EXTRA_LIGHT),
            Option::ColorBlindFilter => {
                self.color_blind_filter =
                    next_filter(self.color_blind_filter, increase);
                return;
            }
            Option::InvulnerabilityColors => {
                self.invulnerability_colors = increase;
                return;
            }
            Option::FlickeringLights => {
                self.flickering_lights = increase;
                return;
            }
            Option::WeaponFlashLighting => {
                self.weapon_flash_lighting = increase;
                return;
            }
            Option::WeaponFlashSprite => {
                self.weapon_flash_sprite = increase;
                return;
            }
        };
        *number = if increase {
            number.saturating_add(step).min(most)
        } else {
            number.saturating_sub(step)
        };
    }

    /// Whether `option` is on, if it is a switch.
    pub(crate) const fn switch(
        self,
        option: AccessibilityOption,
    ) -> Option<bool> {
        match option {
            AccessibilityOption::FlickeringLights => {
                Some(self.flickering_lights)
            }
            AccessibilityOption::WeaponFlashLighting => {
                Some(self.weapon_flash_lighting)
            }
            AccessibilityOption::WeaponFlashSprite => {
                Some(self.weapon_flash_sprite)
            }
            AccessibilityOption::InvulnerabilityColors => {
                Some(self.invulnerability_colors)
            }
            _ => None,
        }
    }

    /// What the menu shows for an `option` that is no switch.
    pub(crate) fn value(self, option: AccessibilityOption) -> String {
        use AccessibilityOption as Option;
        let percent = match option {
            Option::ViewBob => self.view_bob,
            Option::WeaponBob => self.weapon_bob,
            Option::DamageTint => self.damage_tint,
            Option::PickupTint => self.pickup_tint,
            Option::ExtraLight => return self.extra_light.to_string(),
            Option::ColorBlindFilter => {
                return match self.color_blind_filter {
                    ColorBlindFilter::Off => "OFF",
                    ColorBlindFilter::Protanopia => "Protanopia",
                    ColorBlindFilter::Deuteranopia => "Deuteranopia",
                    ColorBlindFilter::Tritanopia => "Tritanopia",
                }
                .to_owned();
            }
            Option::InvulnerabilityColors
            | Option::FlickeringLights
            | Option::WeaponFlashLighting
            | Option::WeaponFlashSprite => return String::new(),
        };
        format!("{percent}%")
    }
}

fn next_filter(filter: ColorBlindFilter, forward: bool) -> ColorBlindFilter {
    let count = ColorBlindFilter::ALL.len();
    let step = if forward { 1 } else { count - 1 };
    ColorBlindFilter::ALL
        .get((filter as usize + step) % count)
        .copied()
        .unwrap_or_default()
}

fn fraction(percent: u8) -> f64 {
    f64::from(percent) / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentages_step_by_ten_and_stop_at_both_ends() {
        let mut accessibility = Accessibility::default();
        let option = AccessibilityOption::ViewBob;
        accessibility.change(option, true);
        assert_eq!(accessibility, Accessibility::default());
        accessibility.change(option, false);
        assert_eq!(accessibility.value(option), "90%");
        for _ in 0..20 {
            accessibility.change(option, false);
        }
        assert_eq!(accessibility.value(option), "0%");
        assert_eq!(accessibility.view_bob_scale(), 0.0);
        assert_eq!(accessibility.weapon_bob_scale(), 1.0);
    }

    #[test]
    fn extra_light_and_the_weapon_flash_add_up_unless_the_flash_is_off() {
        let mut accessibility = Accessibility::default();
        assert_eq!(accessibility.light_steps(2), 2);
        for _ in 0..20 {
            accessibility.change(AccessibilityOption::ExtraLight, true);
        }
        assert_eq!(accessibility.extra_light, MAX_EXTRA_LIGHT);
        assert_eq!(accessibility.light_steps(2), 10);
        accessibility.change(AccessibilityOption::WeaponFlashLighting, false);
        assert_eq!(accessibility.light_steps(2), 8);
    }

    #[test]
    fn the_filters_wrap_both_ways() {
        let option = AccessibilityOption::ColorBlindFilter;
        let mut accessibility = Accessibility::default();
        let mut seen = Vec::new();
        for _ in ColorBlindFilter::ALL {
            seen.push(accessibility.color_blind_filter);
            accessibility.change(option, true);
        }
        assert_eq!(seen, ColorBlindFilter::ALL);
        assert_eq!(accessibility, Accessibility::default());
        accessibility.change(option, false);
        assert_eq!(accessibility.value(option), "Tritanopia");
    }
}
