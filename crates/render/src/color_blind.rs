//! A palette filter that shifts colours a colour blind player cannot tell
//! apart.
//!
//! It shows each colour with what the player would miss moved into the
//! channels they see, as in O. Fidaner, P. Lin and N. Ozguven, "Analysis of
//! Color Blindness" (2005). What they miss comes from simulating their
//! vision with the severity 1.0 matrices of G. M. Machado, M. M. Oliveira and
//! L. A. F. Fernandes, "A Physiologically-based Model for Simulation of Color
//! Vision Deficiency" (2009, doi:10.1109/TVCG.2009.113).

use std::borrow::Cow;

use glam::{Mat3, Vec3};

/// The colour vision deficiency the picture is filtered for.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ColorBlindFilter {
    #[default]
    /// Leave palette colours unchanged.
    Off,
    /// No red cones.
    Protanopia,
    /// No green cones.
    Deuteranopia,
    /// No blue cones.
    Tritanopia,
}

/// Rows of linear RGB weights.
type Rows = [[f32; 3]; 3];

const PROTANOPIA: Rows = [
    [0.152_286, 1.052_583, -0.204_868],
    [0.114_503, 0.786_281, 0.099_216],
    [-0.003_882, -0.048_116, 1.051_998],
];
const DEUTERANOPIA: Rows = [
    [0.367_322, 0.860_646, -0.227_968],
    [0.280_085, 0.672_501, 0.047_413],
    [-0.011_820, 0.042_940, 0.968_881],
];
const TRITANOPIA: Rows = [
    [1.255_528, -0.076_749, -0.178_779],
    [-0.078_411, 0.930_809, 0.147_602],
    [0.004_733, 0.691_367, 0.303_900],
];
/// Moves missed red into green and blue.
const RED_TO_OTHERS: Rows = [[0.0; 3], [0.7, 1.0, 0.0], [0.7, 0.0, 1.0]];
/// Moves missed blue into red and green.
const BLUE_TO_OTHERS: Rows = [[1.0, 0.0, 0.7], [0.0, 1.0, 0.7], [0.0; 3]];

impl ColorBlindFilter {
    /// All supported filter choices, including Off.
    pub const ALL: [Self; 4] =
        [Self::Off, Self::Protanopia, Self::Deuteranopia, Self::Tritanopia];

    /// The linear RGB matrix of the filter, if it changes anything.
    fn matrix(self) -> Option<Mat3> {
        let (seen, shift) = match self {
            Self::Off => return None,
            Self::Protanopia => (PROTANOPIA, RED_TO_OTHERS),
            Self::Deuteranopia => (DEUTERANOPIA, RED_TO_OTHERS),
            Self::Tritanopia => (TRITANOPIA, BLUE_TO_OTHERS),
        };
        let matrix = |rows: Rows| Mat3::from_cols_array_2d(&rows).transpose();
        let missed = Mat3::IDENTITY - matrix(seen);
        Some(Mat3::IDENTITY + matrix(shift) * missed)
    }

    /// RGBA8 sRGB `pixels` with the filter applied; alpha stays.
    pub(super) fn apply(self, pixels: &[u8]) -> Cow<'_, [u8]> {
        let Some(matrix) = self.matrix() else {
            return Cow::Borrowed(pixels);
        };
        let linear: Vec<f32> = (0..=u8::MAX).map(to_linear).collect();
        let decode = |value: u8| {
            linear.get(usize::from(value)).copied().unwrap_or_default()
        };
        let mut filtered = pixels.to_vec();
        for pixel in filtered.as_chunks_mut::<4>().0 {
            let [red, green, blue, _] = pixel;
            let color =
                matrix * Vec3::new(decode(*red), decode(*green), decode(*blue));
            [*red, *green, *blue] = color.to_array().map(to_srgb);
        }
        Cow::Owned(filtered)
    }
}

fn to_linear(value: u8) -> f32 {
    let value = f32::from(value) / 255.0;
    if value <= 0.040_45 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn to_srgb(value: f32) -> u8 {
    let value = value.clamp(0.0, 1.0);
    let encoded = if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    };
    (255.0 * encoded).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_keep_greys_and_alpha_and_off_changes_nothing() {
        let colors = [0, 0, 0, 255, 90, 90, 90, 7, 255, 255, 255, 0];
        for filter in ColorBlindFilter::ALL {
            let filtered = filter.apply(&colors);
            for (old, new) in colors.iter().zip(filtered.iter()) {
                assert!(old.abs_diff(*new) <= 1, "{filter:?} {filtered:?}");
            }
        }
        let red = [200, 30, 20, 255];
        assert!(matches!(
            ColorBlindFilter::Off.apply(&red),
            Cow::Borrowed(same) if same == red
        ));
    }

    #[test]
    fn filters_spread_colors_the_player_confuses() {
        let seen = |matrix: Rows, color: &[u8]| {
            let [red, green, blue] = [0, 1, 2].map(|at| to_linear(color[at]));
            Mat3::from_cols_array_2d(&matrix).transpose()
                * Vec3::new(red, green, blue)
        };
        // Two colours that differ mostly in the missing cone's response.
        for (filter, matrix, pair) in [
            (
                ColorBlindFilter::Protanopia,
                PROTANOPIA,
                [[160, 60, 40, 255], [60, 80, 40, 255]],
            ),
            (
                ColorBlindFilter::Deuteranopia,
                DEUTERANOPIA,
                [[160, 80, 40, 255], [90, 110, 40, 255]],
            ),
            (
                ColorBlindFilter::Tritanopia,
                TRITANOPIA,
                [[60, 110, 180, 255], [60, 120, 90, 255]],
            ),
        ] {
            let [first, second] = pair;
            let before = seen(matrix, &first).distance(seen(matrix, &second));
            let after = seen(matrix, &filter.apply(&first))
                .distance(seen(matrix, &filter.apply(&second)));
            assert!(after > before * 1.1, "{filter:?} {before} {after}");
        }
    }
}
