//! The weapons that pass by while the player changes from one to another.

use redlink_resources::LumpName;

/// The icons of Doom's weapons, by their numbers in patches: the start of the
/// name that source ports give the picture, and the sprite of the weapon as it
/// lies on the floor, for WADs without such pictures.
/// Source: `SBARDEF` in Woof; `mobjinfo` for the sprites.
const ICONS: [(&str, Option<&str>); 9] = [
    ("SMFIST", None),
    ("SMPISG", None),
    ("SMSHOT", Some("SHOTA0")),
    ("SMMGUN", Some("MGUNA0")),
    ("SMLAUN", Some("LAUNA0")),
    ("SMPLAS", Some("PLASA0")),
    ("SMBFGG", Some("BFUGA0")),
    ("SMCSAW", Some("CSAWA0")),
    ("SMSGN2", Some("SGN2A0")),
];
/// The icon of a weapon whose patch names none.
const UNKNOWN: &str = "SMUNKN";

/// The pictures that can stand for a weapon.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct StatusBarIcon {
    pub(super) usual: Option<LumpName>,
    pub(super) chosen: Option<LumpName>,
    /// Stands in for the others where the WADs lack them.
    pub(super) sprite: Option<LumpName>,
    /// The weapon in the player's hands, for one without any of these.
    pub(super) held: Option<LumpName>,
}

impl StatusBarIcon {
    /// Those of the weapon with this `number`, for which the definitions of
    /// the game name `icon`, and which looks like `held` in the player's
    /// hands.
    #[must_use]
    pub fn new(number: u32, icon: LumpName, held: Option<LumpName>) -> Self {
        let known = if icon.as_str() == UNKNOWN {
            usize::try_from(number).ok().and_then(|it| ICONS.get(it))
        } else {
            ICONS.iter().find(|(stem, _)| *stem == icon.as_str())
        };
        let &(stem, sprite) = known.unwrap_or(&(icon.as_str(), None));
        let name = |end| LumpName::parse(&format!("{stem}{end}")).ok();
        Self {
            usual: name("0"),
            chosen: name("1"),
            sprite: sprite.and_then(|it| LumpName::parse(it).ok()),
            held,
        }
    }

    pub(super) fn names(self) -> impl Iterator<Item = LumpName> {
        [self.usual, self.chosen, self.sprite, self.held].into_iter().flatten()
    }
}

/// The weapons of the player, while they pass by.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StatusBarCarousel {
    /// In the order they stand in; none hides them all.
    pub weapons: Vec<StatusBarIcon>,
    /// The place of the chosen one.
    pub chosen: usize,
    /// How many places the chosen one is still away from the middle.
    pub away: f32,
}
