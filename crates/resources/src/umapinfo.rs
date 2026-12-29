//! What `UMAPINFO` lumps say about maps. Only their skies are read yet.

use crate::map_text::Token;
use crate::map_titles::{map_entry, mapinfo_tokens};
use crate::{LumpName, ResourceStore};

impl ResourceStore {
    /// The sky texture that `UMAPINFO` gives a map, its `skytexture`.
    /// Returns `None` if the map has the sky its name selects.
    ///
    /// The entry of the WAD mounted last counts as a whole, so without a
    /// sky it hides the one an earlier WAD gave.
    ///
    /// ```
    /// use redlink_resources::ResourceStore;
    ///
    /// assert_eq!(ResourceStore::new().map_sky("MAP01"), None);
    /// ```
    #[must_use]
    pub fn map_sky(&self, marker: &str) -> Option<LumpName> {
        self.mount_ids()
            .filter_map(|mount| {
                let tokens = mapinfo_tokens(&self.own_text(mount, "UMAPINFO")?);
                let (_, block) = map_entry(&tokens, marker)?;
                Some(sky_in(block))
            })
            .last()
            .flatten()
    }
}

/// The last `skytexture` in a map's block.
fn sky_in(block: &[Token]) -> Option<LumpName> {
    let at = block.iter().rposition(|word| word.is_word("skytexture"))?;
    LumpName::parse(&block.get(at + 1)?.clone().into_text()).ok()
}
