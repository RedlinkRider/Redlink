//! How much ammunition there is to carry and to find.

/// Doubles ammunition, in 65,536ths.
const DOUBLE: u32 = 0x2_0000;
const SINGLE: u32 = 0x1_0000;

/// How much of a kind of ammunition there is to carry and to find.
///
/// The original knows only the first three. The others are those of ID24:
/// `None` for one that no patch sets, so that it follows from them by the
/// original's arithmetic.
///
/// ```
/// use redlink_definitions::actors::AmmoType;
/// use redlink_definitions::{AmmoSource, GameDefinitions};
///
/// let mut shells = GameDefinitions::builtin().ammo(AmmoType::Shells);
/// assert_eq!((shells.max, shells.max_with_backpack()), (50, 100));
/// assert_eq!(shells.amount(AmmoSource::Box, false), 20);
/// assert_eq!(shells.amount(AmmoSource::Weapon, false), 8);
/// assert_eq!(shells.amount(AmmoSource::Weapon, true), 4);
/// // Twice as much on the easiest skill, the first.
/// assert_eq!(shells.for_skill(4, 1), 8);
///
/// shells.box_amount = Some(25);
/// assert_eq!(shells.amount(AmmoSource::Box, false), 25);
/// assert_eq!(shells.amount(AmmoSource::Box, true), 12);
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AmmoDefinition {
    /// The most the player can carry without a backpack. Source: `maxammo`.
    pub max: u16,
    /// What a clip or its like gives. Source: `clipammo`.
    pub per_clip: u16,
    /// What the player starts with. Source: `Initial ammo`.
    pub initial: u16,
    /// The most the player can carry with a backpack. Source: `Max upgraded
    /// ammo`.
    pub max_upgraded: Option<u16>,
    /// What a box gives. Source: `Box ammo`.
    pub box_amount: Option<u16>,
    /// What a backpack gives. Source: `Backpack ammo`.
    pub backpack_amount: Option<u16>,
    /// What a weapon gives. Source: `Weapon ammo`.
    pub weapon_amount: Option<u16>,
    /// What a dropped clip gives. Source: `Dropped ammo`.
    pub dropped_clip: Option<u16>,
    /// What a dropped box gives. Source: `Dropped box ammo`.
    pub dropped_box: Option<u16>,
    /// What a dropped backpack gives. Source: `Dropped backpack ammo`.
    pub dropped_backpack: Option<u16>,
    /// What a dropped weapon gives. Source: `Dropped weapon ammo`.
    pub dropped_weapon: Option<u16>,
    /// What a weapon gives in deathmatch. Source: `Deathmatch weapon ammo`.
    pub deathmatch_weapon: Option<u16>,
    /// What each skill multiplies all of these by, in 65,536ths, from the
    /// easiest. Source: `Skill 1 multiplier` to `Skill 5 multiplier`.
    pub skill_factors: [u32; 5],
}

/// What ammunition is found in. See the [example](AmmoDefinition).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AmmoSource {
    /// A clip or its like, such as one rocket.
    Clip,
    /// A box or its like, such as a cell pack.
    Box,
    /// A weapon that uses it.
    Weapon,
    /// The same in deathmatch.
    DeathmatchWeapon,
    /// A backpack.
    Backpack,
}

impl AmmoDefinition {
    /// The most the player can carry with a backpack. See the
    /// [example](Self).
    #[must_use]
    pub fn max_with_backpack(&self) -> u16 {
        self.max_upgraded.unwrap_or_else(|| self.max.saturating_mul(2))
    }

    /// What `source` gives, or a `dropped` one, before the skill counts. See
    /// the [example](Self).
    #[must_use]
    pub fn amount(&self, source: AmmoSource, dropped: bool) -> u16 {
        let clips = |count| self.per_clip.saturating_mul(count);
        let (whole, less) = match source {
            AmmoSource::Clip => (self.per_clip, self.dropped_clip),
            AmmoSource::Box => {
                (self.box_amount.unwrap_or(clips(5)), self.dropped_box)
            }
            AmmoSource::Weapon => {
                (self.weapon_amount.unwrap_or(clips(2)), self.dropped_weapon)
            }
            AmmoSource::DeathmatchWeapon => (
                self.deathmatch_weapon.unwrap_or(clips(5)),
                self.dropped_weapon,
            ),
            AmmoSource::Backpack => (
                self.backpack_amount.unwrap_or(self.per_clip),
                self.dropped_backpack,
            ),
        };
        if dropped { less.unwrap_or(whole / 2) } else { whole }
    }

    /// What `amount` is on a skill, numbered from 1, the easiest. See the
    /// [example](Self).
    #[must_use]
    pub fn for_skill(&self, amount: u16, skill: u8) -> u16 {
        let index = usize::from(skill.saturating_sub(1));
        let factor = self.skill_factors.get(index).copied().unwrap_or(SINGLE);
        let given = (u64::from(amount) * u64::from(factor)) >> 16;
        u16::try_from(given).unwrap_or(u16::MAX)
    }

    /// Lets everything but the first three and the skills follow from them
    /// again, as for a patch that knows only the original's fields.
    ///
    /// ```
    /// use redlink_definitions::AmmoDefinition;
    ///
    /// let set = AmmoDefinition { box_amount: Some(9), ..Default::default() };
    /// assert_eq!(set.with_original_amounts(), AmmoDefinition::default());
    /// ```
    #[must_use]
    pub fn with_original_amounts(self) -> Self {
        Self {
            max: self.max,
            per_clip: self.per_clip,
            initial: self.initial,
            skill_factors: self.skill_factors,
            ..Self::default()
        }
    }
}

impl Default for AmmoDefinition {
    fn default() -> Self {
        Self {
            max: 0,
            per_clip: 0,
            initial: 0,
            max_upgraded: None,
            box_amount: None,
            backpack_amount: None,
            weapon_amount: None,
            dropped_clip: None,
            dropped_box: None,
            dropped_backpack: None,
            dropped_weapon: None,
            deathmatch_weapon: None,
            skill_factors: [DOUBLE, SINGLE, SINGLE, SINGLE, DOUBLE],
        }
    }
}
