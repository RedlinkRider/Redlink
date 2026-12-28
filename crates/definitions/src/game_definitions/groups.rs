//! The groups of things that spare each other. Source: the MBF21
//! specification.

/// The MBF21 groups a thing is in, each by its number; [`None`] leaves it to
/// the rules of the original.
///
/// ```
/// use redlink_definitions::ThingGroups;
///
/// let first = ThingGroups { infighting: Some(1), ..ThingGroups::default() };
/// assert!(first.fights_beside(first));
/// assert!(!first.fights_beside(ThingGroups::default()));
///
/// // Missiles spare the group, or with a negative number nobody.
/// let shots = |projectile| ThingGroups { projectile, ..ThingGroups::default() };
/// assert!(shots(Some(2)).withstands_shots_of(shots(Some(2)), false));
/// assert!(!shots(Some(-1)).withstands_shots_of(shots(Some(-1)), true));
/// // Without groups they spare the shooter's own species.
/// assert!(shots(None).withstands_shots_of(shots(None), true));
///
/// let safe = ThingGroups { splash: Some(3), ..ThingGroups::default() };
/// assert!(safe.withstands_splash_of(safe));
/// ```
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ThingGroups {
    /// Its members do not turn on each other. Source: `Infighting group`.
    pub infighting: Option<i32>,
    /// Its members' missiles do not hurt each other; a negative one has no
    /// members. Source: `Projectile group`.
    pub projectile: Option<i32>,
    /// Its members' explosions do not hurt each other. Source:
    /// `Splash group`.
    pub splash: Option<i32>,
}

impl ThingGroups {
    /// Whether a thing in these groups never turns on an attacker in
    /// `others`. See the [example](Self).
    #[must_use]
    pub fn fights_beside(self, others: Self) -> bool {
        self.infighting.is_some() && self.infighting == others.infighting
    }

    /// Whether missiles of a shooter in `others` do a thing in these groups
    /// no harm. `same_species` says whether the original spares it.
    /// See the [example](Self).
    #[must_use]
    pub fn withstands_shots_of(self, others: Self, same_species: bool) -> bool {
        match (self.projectile, others.projectile) {
            (None, None) => same_species,
            (Some(own), Some(other)) => own >= 0 && own == other,
            _ => false,
        }
    }

    /// Whether an explosion of a thing in `others` does one in these groups no
    /// harm. See the [example](Self).
    #[must_use]
    pub fn withstands_splash_of(self, others: Self) -> bool {
        self.splash.is_some() && self.splash == others.splash
    }
}
