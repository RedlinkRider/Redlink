//! Finds the music lumps of levels and screens.

use redlink_definitions::classic_level_music;

use crate::{LumpName, Namespace, ResourceId, ResourceStore};

impl ResourceStore {
    /// Resolves the mounted music lump for a classic Doom level marker.
    ///
    /// The `music` of the map's `UMAPINFO` entry wins if that lump is there.
    /// Then a map-specific `D_<marker>` wins when present. Otherwise the classic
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
    /// // The title screen's track, in its version for OPL chips if there is one.
    /// let intro = store.find_music(LumpName::parse("D_INTRO")?, true);
    /// println!("{:?}", intro.and_then(|id| store.original_name(id)));
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn find_level_music(&self, map: LumpName) -> Option<ResourceId> {
        let entry = self.game_definitions().map_entry(map.as_str());
        if let Some(id) = entry
            .and_then(|entry| entry.music)
            .and_then(|name| self.find(Namespace::Global, name))
        {
            return Some(id);
        }
        let mut direct = [0; 8];
        direct[..2].copy_from_slice(b"D_");
        if let Some(marker) = direct.get_mut(2..2 + map.as_str().len()) {
            marker.copy_from_slice(map.as_str().as_bytes());
            if let Some(id) = std::str::from_utf8(&direct)
                .ok()
                .and_then(|name| LumpName::parse(name).ok())
                .and_then(|name| self.find_music(name, false))
            {
                return Some(id);
            }
        }
        let fallback = LumpName::parse(classic_level_music(map)?).ok()?;
        self.find_music(fallback, false)
    }

    /// Resolves a named music lump, preferring the OPL title intro when asked.
    /// The songs a DeHackEd patch renames are found under their new names.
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
        let renamed = self.game_definitions().music_lump(name);
        if opl_intro
            && renamed == name
            && name.as_str() == "D_INTRO"
            && let Some(intro_a) = LumpName::parse("D_INTROA")
                .ok()
                .and_then(|intro_a| self.find(Namespace::Global, intro_a))
        {
            return Some(intro_a);
        }
        self.find(Namespace::Global, renamed)
    }
}
