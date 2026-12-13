//! Accessibility preferences. They change only what is drawn, never the game.

use redlink_engine::TintStrength;

/// The steps a percentage changes by.
const PERCENT_STEP: u8 = 10;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AccessibilityOption {
    ViewBob,
    WeaponBob,
    DamageTint,
    PickupTint,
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
}

impl Default for Accessibility {
    fn default() -> Self {
        Self {
            view_bob: 100,
            weapon_bob: 100,
            damage_tint: 100,
            pickup_tint: 100,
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

    /// Moves `option` one step up or down, stopping at either end.
    pub(crate) fn change(
        &mut self,
        option: AccessibilityOption,
        increase: bool,
    ) {
        let percent = match option {
            AccessibilityOption::ViewBob => &mut self.view_bob,
            AccessibilityOption::WeaponBob => &mut self.weapon_bob,
            AccessibilityOption::DamageTint => &mut self.damage_tint,
            AccessibilityOption::PickupTint => &mut self.pickup_tint,
        };
        *percent = if increase {
            (*percent + PERCENT_STEP).min(100)
        } else {
            percent.saturating_sub(PERCENT_STEP)
        };
    }

    /// What the menu shows for `option`.
    pub(crate) fn value(self, option: AccessibilityOption) -> String {
        let percent = match option {
            AccessibilityOption::ViewBob => self.view_bob,
            AccessibilityOption::WeaponBob => self.weapon_bob,
            AccessibilityOption::DamageTint => self.damage_tint,
            AccessibilityOption::PickupTint => self.pickup_tint,
        };
        format!("{percent}%")
    }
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
}
