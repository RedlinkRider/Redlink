//! Mounting the WADs a game launches with, and the lumps every scene needs.

use std::path::Path;

use redlink_definitions::CompatibilityProfile;

use crate::{
    AnimatedDefinition, ColormapSet, IwadProfile, LumpName, MountId, Namespace,
    Palette, PaletteSet, ResourceError, ResourceStore, SwitchDefinition,
};

/// Boom's texture animation and switch definitions, each when present.
pub type TextureDefinitions =
    (Option<Vec<AnimatedDefinition>>, Option<Vec<SwitchDefinition>>);

impl ResourceStore {
    /// Opens a recognized base game without add-ons. See the [crate example](crate).
    ///
    /// # Errors
    ///
    /// Returns the same file, format and identification errors as [`Self::mount_game`].
    pub fn mount_iwad(
        iwad: impl AsRef<Path>,
    ) -> Result<(Self, IwadProfile), ResourceError> {
        Self::mount_game(iwad, &[] as &[&Path])
    }

    /// Mounts a base IWAD, then the add-on WADs in the order given.
    ///
    /// # Errors
    ///
    /// Fails on unreadable or malformed WADs, when no IWAD adapter recognizes the base, and refuses add-ons
    /// with a shareware IWAD as the original does. Source: `D_DoomMain`.
    pub fn mount_game(
        iwad: impl AsRef<Path>,
        files: &[impl AsRef<Path>],
    ) -> Result<(Self, IwadProfile), ResourceError> {
        let mut resources = Self::new();
        let base = resources.mount_wad_path(iwad)?;
        let profile = resources.require_iwad_profile(base)?;
        if profile.shareware && !files.is_empty() {
            return Err(ResourceError::SharewareAddOns);
        }
        for file in files {
            resources.mount_wad_path(file)?;
        }
        Ok((resources, profile))
    }

    /// The identity of a mounted base IWAD, or an error naming the WAD no
    /// IWAD adapter recognizes.
    ///
    /// # Errors
    ///
    /// Returns [`ResourceError::UnknownMount`] for an unrecognized mount ID or
    /// [`ResourceError::UnsupportedIwad`] for a mount without a recognized profile.
    pub fn require_iwad_profile(
        &self,
        base: MountId,
    ) -> Result<IwadProfile, ResourceError> {
        if let Some(profile) = self.iwad_profile(base) {
            return Ok(profile);
        }
        let source =
            self.mount_source(base).ok_or(ResourceError::UnknownMount)?;
        Err(ResourceError::UnsupportedIwad(source.to_owned()))
    }

    /// Every `PLAYPAL` palette, and the first, which draws the game.
    ///
    /// # Errors
    ///
    /// Returns an error when the resolved `PLAYPAL` is missing, malformed or empty.
    pub fn decode_game_palettes(
        &self,
    ) -> Result<(PaletteSet, Palette), ResourceError> {
        let palettes = self.decode_palette_set(self.require("PLAYPAL")?)?;
        let palette = palettes
            .palettes()
            .first()
            .ok_or(ResourceError::EmptyPaletteSet)?
            .clone();
        Ok((palettes, palette))
    }

    /// The `COLORMAP` light tables.
    ///
    /// # Errors
    ///
    /// Returns an error when the resolved `COLORMAP` is missing or malformed.
    pub fn decode_game_colormaps(&self) -> Result<ColormapSet, ResourceError> {
        self.decode_colormaps(self.require("COLORMAP")?)
    }

    /// The `ANIMATED` and `SWITCHES` definitions, each when present and
    /// read by `profile`.
    ///
    /// # Errors
    ///
    /// Returns a decode error for a malformed definition lump read by the profile.
    /// A profile that ignores these lumps returns `(None, None)`.
    ///
    /// ```
    /// use redlink_resources::ResourceStore;
    /// use redlink_definitions::{CompatLevel, CompatibilityProfile, GameFamily};
    ///
    /// let store = ResourceStore::new();
    /// let profile = CompatibilityProfile::new(GameFamily::Doom, CompatLevel::Boom);
    /// let (animations, switches) = store.decode_texture_definitions(profile)?;
    /// assert!(animations.is_none() && switches.is_none());
    /// # Ok::<(), redlink_resources::ResourceError>(())
    /// ```
    pub fn decode_texture_definitions(
        &self,
        profile: CompatibilityProfile,
    ) -> Result<TextureDefinitions, ResourceError> {
        if !profile.has_texture_definition_lumps() {
            return Ok((None, None));
        }
        let animated = self
            .find_global("ANIMATED")?
            .map(|id| self.decode_animated(id))
            .transpose()?;
        let switches = self
            .find_global("SWITCHES")?
            .map(|id| self.decode_switches(id))
            .transpose()?;
        Ok((animated, switches))
    }

    fn find_global(
        &self,
        name: &'static str,
    ) -> Result<Option<crate::ResourceId>, ResourceError> {
        let name = LumpName::parse(name)
            .map_err(|_| ResourceError::MissingRequiredLump(name))?;
        Ok(self.find(Namespace::Global, name))
    }

    fn require(
        &self,
        name: &'static str,
    ) -> Result<crate::ResourceId, ResourceError> {
        self.find_global(name)?.ok_or(ResourceError::MissingRequiredLump(name))
    }
}
