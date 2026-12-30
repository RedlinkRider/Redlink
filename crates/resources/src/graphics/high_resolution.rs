//! Pictures of more detail that WADs bring for others.

use tracing::warn;

use super::{IndexedImage, Palette};
use crate::{LumpName, MountId, Namespace, ResourceStore};

impl ResourceStore {
    /// The high-resolution picture that a WAD brings for the picture `name`,
    /// between ZDoom's markers `HI_START` and `HI_END`. It is to be drawn at
    /// the size and with the offsets of that one, whose WAD is `replaced`:
    /// a WAD mounted later has a picture of its own, for which it does not
    /// stand. `None` also for one that cannot be decoded, which is logged.
    ///
    /// ```
    /// use redlink_resources::{LumpName, Namespace, Palette, ResourceStore};
    ///
    /// /// How many pixels of a more detailed title page make one of the page.
    /// fn title_detail(store: &ResourceStore, palette: &Palette) -> Option<u16> {
    ///     let name = LumpName::parse("TITLEPIC").ok()?;
    ///     let page = store.find(Namespace::Global, name)?;
    ///     let image = store.decode_picture_with_palette(page, palette).ok()?;
    ///     let detailed = store.decode_high_resolution(name, page.mount(), palette)?;
    ///     Some(detailed.width / image.width)
    /// }
    /// ```
    #[must_use]
    pub fn decode_high_resolution(
        &self,
        name: LumpName,
        replaced: MountId,
        palette: &Palette,
    ) -> Option<IndexedImage> {
        let id = self
            .find(Namespace::HighResolution, name)
            .filter(|id| id.mount() >= replaced)?;
        self.decode_picture_with_palette(id, palette)
            .inspect_err(|error| {
                warn!(%error, "high-resolution picture could not be decoded; using the ordinary one");
            })
            .ok()
    }
}
