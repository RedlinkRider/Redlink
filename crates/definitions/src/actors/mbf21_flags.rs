//! The flags MBF21 added to things. Many stand for rules that the original
//! keeps for one class, so that patches can give them to others. Source: the
//! MBF21 specification.

/// One flag of [`Mbf21Flags`].
///
/// ```
/// use redlink_definitions::actors::Mbf21Flag;
///
/// assert_eq!(Mbf21Flag::from_name("rip"), Some(Mbf21Flag::Rip));
/// assert_eq!(Mbf21Flag::Rip.bit(), 0x2_0000);
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Mbf21Flag {
    /// Falls with an eighth of the usual gravity.
    LowGravity = 0x1,
    /// Fires at nothing far away, as an arch-vile.
    ShortMissileRange = 0x2,
    /// Nobody turns on it for its attacks, as with an arch-vile.
    DamageIgnored = 0x4,
    /// Takes no splash damage, as a cyberdemon.
    NoRadiusDamage = 0x8,
    /// Its splash damage hurts even those that take none.
    ForceRadiusDamage = 0x10,
    /// Fires more often at a distance, as a cyberdemon.
    HigherMissileChance = 0x20,
    /// Fires as if its target were half as far, as a revenant.
    RangeHalf = 0x40,
    /// Turns on another attacker at any time, as an arch-vile.
    NoThreshold = 0x80,
    /// Fires at nothing near, but goes on to its melee attack, as a revenant.
    LongMelee = 0x100,
    /// Makes its sight and death sounds everywhere and takes no splash damage.
    Boss = 0x200,
    /// Its death lowers the floors tagged 666 on MAP07, as a mancubus's.
    Map07Boss1 = 0x400,
    /// Its death raises the floors tagged 667 on MAP07, as an arachnotron's.
    Map07Boss2 = 0x800,
    /// The boss of E1M8.
    E1M8Boss = 0x1000,
    /// The boss of E2M8.
    E2M8Boss = 0x2000,
    /// The boss of E3M8.
    E3M8Boss = 0x4000,
    /// The boss of E4M6.
    E4M6Boss = 0x8000,
    /// The boss of E4M8.
    E4M8Boss = 0x1_0000,
    /// As a missile, flies through what it hurts.
    Rip = 0x2_0000,
    /// Makes its sight and death sounds everywhere, as a cyberdemon.
    FullVolumeSounds = 0x4_0000,
}

/// The names patches give the flags.
const NAMES: [(&str, Mbf21Flag); 19] = [
    ("LOGRAV", Mbf21Flag::LowGravity),
    ("SHORTMRANGE", Mbf21Flag::ShortMissileRange),
    ("DMGIGNORED", Mbf21Flag::DamageIgnored),
    ("NORADIUSDMG", Mbf21Flag::NoRadiusDamage),
    ("FORCERADIUSDMG", Mbf21Flag::ForceRadiusDamage),
    ("HIGHERMPROB", Mbf21Flag::HigherMissileChance),
    ("RANGEHALF", Mbf21Flag::RangeHalf),
    ("NOTHRESHOLD", Mbf21Flag::NoThreshold),
    ("LONGMELEE", Mbf21Flag::LongMelee),
    ("BOSS", Mbf21Flag::Boss),
    ("MAP07BOSS1", Mbf21Flag::Map07Boss1),
    ("MAP07BOSS2", Mbf21Flag::Map07Boss2),
    ("E1M8BOSS", Mbf21Flag::E1M8Boss),
    ("E2M8BOSS", Mbf21Flag::E2M8Boss),
    ("E3M8BOSS", Mbf21Flag::E3M8Boss),
    ("E4M6BOSS", Mbf21Flag::E4M6Boss),
    ("E4M8BOSS", Mbf21Flag::E4M8Boss),
    ("RIP", Mbf21Flag::Rip),
    ("FULLVOLSOUNDS", Mbf21Flag::FullVolumeSounds),
];

impl Mbf21Flag {
    /// The flag a patch calls `name`, in any case. See the [example](Self).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        NAMES
            .iter()
            .find(|(known, _)| known.eq_ignore_ascii_case(name))
            .map(|&(_, flag)| flag)
    }

    /// Its bit in a number that has them all. See the [example](Self).
    #[must_use]
    pub const fn bit(self) -> u32 {
        self as u32
    }
}

/// The MBF21 flags of a thing.
///
/// ```
/// use redlink_definitions::GameDefinitions;
/// use redlink_definitions::actors::{ActorClass, Mbf21Flag, Mbf21Flags};
///
/// let vile = GameDefinitions::builtin().actor(ActorClass::Archvile);
/// assert!(vile.flags.mbf21.has(Mbf21Flag::NoThreshold));
/// assert!(!vile.flags.mbf21.has(Mbf21Flag::Rip));
/// let flags = Mbf21Flags::from_bits(0x1 | 0x2_0000);
/// assert!(flags.has(Mbf21Flag::LowGravity) && flags.has(Mbf21Flag::Rip));
/// assert_eq!(flags.bits(), 0x2_0001);
/// ```
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Mbf21Flags(u32);

impl Mbf21Flags {
    /// The flags with their bits in `bits`. See the [example](Self).
    #[must_use]
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// The bits of the flags. See the [example](Self).
    #[must_use]
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Whether `flag` is among them. See the [example](Self).
    #[must_use]
    pub const fn has(self, flag: Mbf21Flag) -> bool {
        self.0 & flag.bit() != 0
    }
}
