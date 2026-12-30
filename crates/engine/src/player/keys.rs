//! The key cards and skull keys a player holds, and the locks they open.

use serde::{Deserialize, Serialize};

use crate::specials::{KeyColor, KeyItem, KeyLock};

/// The keys held in one colour.
#[derive(
    Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize,
)]
struct ColorKeys {
    card: bool,
    skull: bool,
}

impl ColorKeys {
    const BOTH: Self = Self { card: true, skull: true };

    const fn any(self) -> bool {
        self.card || self.skull
    }

    const fn both(self) -> bool {
        self.card && self.skull
    }
}

/// The keys a player holds. Source: `cards`.
#[derive(
    Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize,
)]
pub(super) struct PlayerKeys {
    red: ColorKeys,
    blue: ColorKeys,
    yellow: ColorKeys,
}

impl PlayerKeys {
    pub(super) const ALL: Self = Self {
        red: ColorKeys::BOTH,
        blue: ColorKeys::BOTH,
        yellow: ColorKeys::BOTH,
    };

    pub(super) const fn has(self, color: KeyColor, item: KeyItem) -> bool {
        let keys = match color {
            KeyColor::Red => self.red,
            KeyColor::Blue => self.blue,
            KeyColor::Yellow => self.yellow,
        };
        match item {
            KeyItem::Card => keys.card,
            KeyItem::Skull => keys.skull,
            KeyItem::Either => keys.any(),
        }
    }

    pub(super) const fn give(&mut self, color: KeyColor, item: KeyItem) {
        let keys = match color {
            KeyColor::Red => &mut self.red,
            KeyColor::Blue => &mut self.blue,
            KeyColor::Yellow => &mut self.yellow,
        };
        match item {
            KeyItem::Card => keys.card = true,
            KeyItem::Skull => keys.skull = true,
            KeyItem::Either => {}
        }
    }

    pub(super) fn opens(self, lock: KeyLock) -> bool {
        let colors = [self.red, self.blue, self.yellow];
        match lock {
            KeyLock::Color { color, item } => self.has(color, item),
            KeyLock::Any => colors.into_iter().any(ColorKeys::any),
            KeyLock::All { by_color: true } => {
                colors.into_iter().all(ColorKeys::any)
            }
            KeyLock::All { by_color: false } => {
                colors.into_iter().all(ColorKeys::both)
            }
        }
    }
}
