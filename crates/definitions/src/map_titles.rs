//! The original map titles, from the language data.

use crate::language::original_string;

/// The original title for a source name such as `HUSTR_E1M1`, with its
/// level prefix, as the automap shows it.
#[must_use]
pub fn classic_map_title(key: &str) -> Option<&'static str> {
    original_string(&key.to_ascii_uppercase())
}
