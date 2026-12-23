//! Validated lump names.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};

/// A normalized classic WAD lump name.
///
/// Names are limited to the eight ASCII bytes available in a WAD directory
/// entry. ASCII letters are normalized to uppercase for Doom-style lookup.
/// The default is the empty name. The first zero byte terminates a name.
///
/// ```
/// use redlink_definitions::LumpName;
///
/// assert_eq!(LumpName::parse("playpal")?.as_str(), "PLAYPAL");
/// assert!(LumpName::parse("ninebytes").is_err());
/// # Ok::<(), redlink_definitions::LumpNameError>(())
/// ```
#[derive(Clone, Copy, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct LumpName([u8; 8]);

impl LumpName {
    /// Parses an ASCII WAD lump name of at most eight bytes.
    ///
    /// Bytes after the first zero byte do not contribute to the name.
    ///
    /// # Errors
    ///
    /// Rejects non-ASCII input and names longer than eight bytes.
    /// See the [crate example](crate) for both parsing forms.
    pub fn parse(name: &str) -> Result<Self, LumpNameError> {
        if !name.is_ascii() {
            return Err(LumpNameError::NonAscii);
        }
        if name.len() > 8 {
            return Err(LumpNameError::TooLong { length: name.len() });
        }

        let mut bytes = [0; 8];
        for (slot, byte) in
            bytes.iter_mut().zip(name.bytes().take_while(|byte| *byte != 0))
        {
            *slot = byte.to_ascii_uppercase();
        }
        Ok(Self(bytes))
    }

    /// Returns the unpadded, normalized name. See the [example](Self).
    #[must_use]
    pub fn as_str(&self) -> &str {
        let end =
            self.0.iter().position(|byte| *byte == 0).unwrap_or(self.0.len());
        // `parse` only permits ASCII and this type has no public constructor.
        self.0
            .get(..end)
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .unwrap_or("")
    }
}

impl std::str::FromStr for LumpName {
    type Err = LumpNameError;

    fn from_str(name: &str) -> Result<Self, Self::Err> {
        Self::parse(name)
    }
}

impl AsRef<str> for LumpName {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for LumpName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl Serialize for LumpName {
    fn serialize<S: Serializer>(
        &self,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for LumpName {
    fn deserialize<D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Self, D::Error> {
        let name = String::deserialize(deserializer)?;
        Self::parse(&name).map_err(de::Error::custom)
    }
}

/// An invalid classic lump name.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LumpNameError {
    /// WAD lump names are ASCII.
    NonAscii,
    /// A WAD directory name cannot exceed eight bytes.
    TooLong {
        /// Input length in bytes.
        length: usize,
    },
}

impl fmt::Display for LumpNameError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonAscii => formatter.write_str("lump names must be ASCII"),
            Self::TooLong { length } => {
                write!(formatter, "lump name is {length} bytes; maximum is 8")
            }
        }
    }
}

impl std::error::Error for LumpNameError {}
