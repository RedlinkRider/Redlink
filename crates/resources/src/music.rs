use redlink_definitions::classic_level_music;

use crate::{LumpName, Namespace, ResourceId, ResourceStore};

impl ResourceStore {
    /// Resolves the mounted music lump for a classic Doom level marker.
    ///
    /// A map-specific `D_<marker>` wins when present. Otherwise the classic
    /// track for the marker is selected and resolved through the same mounted
    /// global namespace, including normal override precedence. A missing map or
    /// track returns `None`; decoding remains a separate caller operation.
    ///
    /// ```no_run
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// use redlink_resources::{LumpName, ResourceStore};
    /// let (store, _) = ResourceStore::mount_iwad("DOOM1.WAD")?;
    /// if let Some(id) = store.find_level_music(LumpName::parse("E1M1")?) {
    ///     let score = store.decode_mus_score(id)?;
    ///     println!("{} events", score.events().len());
    /// }
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn find_level_music(&self, map: LumpName) -> Option<ResourceId> {
        let direct = format!("D_{}", map.as_str());
        if let Some(id) = LumpName::parse(&direct)
            .ok()
            .and_then(|name| self.find(Namespace::Global, name))
        {
            return Some(id);
        }
        let fallback = LumpName::parse(classic_level_music(map)?).ok()?;
        self.find(Namespace::Global, fallback)
    }

    /// Resolves a named music lump, preferring the OPL title intro when asked.
    ///
    /// With `opl_intro`, only `D_INTRO` gets the classic `D_INTROA` preference;
    /// if that lump is absent, lookup falls back to the requested name. Missing
    /// names return `None`.
    /// See [`ResourceStore::find_level_music`] for a caller example.
    #[must_use]
    pub fn find_music(
        &self,
        name: LumpName,
        opl_intro: bool,
    ) -> Option<ResourceId> {
        if opl_intro
            && name.as_str() == "D_INTRO"
            && let Some(intro_a) = LumpName::parse("D_INTROA")
                .ok()
                .and_then(|intro_a| self.find(Namespace::Global, intro_a))
        {
            return Some(intro_a);
        }
        self.find(Namespace::Global, name)
    }
}
