//! Status bars that a WAD defines, drawn from plain values.

#[cfg(test)]
mod tests;
mod values;

pub use values::{
    StatusBarAmmo, StatusBarCount, StatusBarPower, StatusBarValues,
    StatusBarWeapon,
};

/// The width of a 4:3 screen that is 200 high.
const CLASSIC_WIDTH: f32 = 320.0;
