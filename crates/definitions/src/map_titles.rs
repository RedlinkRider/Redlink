//! The original map titles, from the language data.

use crate::language::Language;

/// The original title for a source name such as `HUSTR_E1M1`, with its
/// level prefix, as the automap shows it, if `language`'s game has it.
#[must_use]
pub fn classic_map_title(
    language: Language,
    key: &str,
) -> Option<&'static str> {
    language.string(&key.to_ascii_uppercase())
}
