//! The flags ID24 added to things. Source: the ID24 specification.

/// One flag of [`Id24Flags`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Id24Flag {
    /// Does not rise again where monsters do.
    NoRespawn = 0x1,
    /// As an item, stays where it is when picked up in single player.
    StaysInSinglePlayer = 0x2,
    /// The same in cooperative play.
    StaysInCooperative = 0x4,
    /// The same in deathmatch.
    StaysInDeathmatch = 0x8,
}

/// The names patches give the flags.
const NAMES: [(&str, Id24Flag); 4] = [
    ("NORESPAWN", Id24Flag::NoRespawn),
    ("SPECIALSTAYSSINGLE", Id24Flag::StaysInSinglePlayer),
    ("SPECIALSTAYSCOOP", Id24Flag::StaysInCooperative),
    ("SPECIALSTAYSDM", Id24Flag::StaysInDeathmatch),
];

impl Id24Flag {
    /// The flag that patches call `name`, in any case. See the
    /// [example](Id24Flags).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        let named = |(it, _): &&(&str, Self)| it.eq_ignore_ascii_case(name);
        NAMES.iter().find(named).map(|&(_, flag)| flag)
    }

    /// Its bit in a patch's `ID24 Bits`. See the [example](Id24Flags).
    #[must_use]
    pub const fn bit(self) -> u32 {
        self as u32
    }
}

/// The ID24 flags of a thing.
///
/// ```
/// use redlink_definitions::actors::{Id24Flag, Id24Flags};
///
/// let flag = Id24Flag::from_name("NoRespawn").ok_or("no such flag")?;
/// let flags = Id24Flags::from_bits(flag.bit());
/// assert!(flags.has(Id24Flag::NoRespawn));
/// assert!(!flags.has(Id24Flag::StaysInSinglePlayer));
/// # Ok::<(), &'static str>(())
/// ```
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Id24Flags(u32);

impl Id24Flags {
    /// The flags with their bits in `bits`. See the [example](Self).
    #[must_use]
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// Whether `flag` is among them. See the [example](Self).
    #[must_use]
    pub const fn has(self, flag: Id24Flag) -> bool {
        self.0 & flag.bit() != 0
    }
}
