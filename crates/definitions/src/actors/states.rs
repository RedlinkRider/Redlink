//! The labels of an actor's states, named as in DECORATE.

/// What a class's states are for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StateLabel {
    /// Initial state.
    Spawn,
    /// Pursue a target.
    See,
    /// Attack at close range.
    Melee,
    /// Attack at a distance.
    Missile,
    /// React to damage.
    Pain,
    /// Die normally.
    Death,
    /// Die from extreme damage.
    XDeath,
    /// Return from death.
    Raise,
    /// Resurrect a corpse.
    Heal,
    /// Raise the weapon.
    Select,
    /// Lower the weapon.
    Deselect,
    /// Wait for player input.
    Ready,
    /// Fire the weapon.
    Fire,
    /// Show a muzzle flash.
    Flash,
    /// The gibs a corpse becomes when a moving sector crushes it, shared by
    /// every actor with `Death` states. Source: `S_GIBS`.
    Crush,
}

impl StateLabel {
    /// Every label, those of actors before those of weapons.
    pub const ALL: [Self; 15] = [
        Self::Spawn,
        Self::See,
        Self::Melee,
        Self::Missile,
        Self::Pain,
        Self::Death,
        Self::XDeath,
        Self::Raise,
        Self::Heal,
        Self::Select,
        Self::Deselect,
        Self::Ready,
        Self::Fire,
        Self::Flash,
        Self::Crush,
    ];
}
