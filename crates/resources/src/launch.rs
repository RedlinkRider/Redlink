//! Mounting the WADs a game launches with, and the lumps every scene needs.

use std::path::Path;

use redlink_definitions::CompatibilityProfile;

use crate::load_list::{LoadList, WadFile};
use crate::{
    AnimatedDefinition, ColormapSet, IwadProfile, LumpName, MountId, Namespace,
    Palette, PaletteSet, ResourceError, ResourceStore, WallTextureCatalog,
    classic_switch_pairs,
};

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
    /// A [`GAMECONF`](crate::GameConf) lump in one of them can name another IWAD,
    /// which takes the place of the given one, and more add-ons, each mounted
    /// before the WAD that asks for it. They are looked for beside that WAD,
    /// then beside the given IWAD; the log names those that are missing. If
    /// one asks for ID24, `id24res.wad` or else Freedoom's `fd24res.wad` is
    /// mounted below the IWAD.
    ///
    /// ```no_run
    /// use redlink_resources::{LumpName, Namespace, ResourceStore};
    ///
    /// let files = ["first.wad", "second.wad"];
    /// let (store, game) = ResourceStore::mount_game("DOOM2.WAD", &files)?;
    /// assert_eq!(store.base_iwad_profile(), Some(game));
    ///
    /// // The add-ons may replace a map or lump of the base game.
    /// let map = LumpName::parse("MAP01")?;
    /// let replaced = store.find_map(map).and_then(|id| store.mount_source(id.mount()));
    /// println!("{replaced:?} holds MAP01: {:?}", store.map_title("MAP01"));
    /// assert!(store.base_iwad_has_map(map));
    /// let palette = LumpName::parse("PLAYPAL")?;
    /// assert!(store.base_iwad_has_lump(Namespace::Global, palette));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Fails on unreadable or malformed WADs, when no IWAD adapter recognizes the base, and refuses add-ons
    /// with a shareware IWAD as the original does. Source: `D_DoomMain`.
    pub fn mount_game(
        iwad: impl AsRef<Path>,
        files: &[impl AsRef<Path>],
    ) -> Result<(Self, IwadProfile), ResourceError> {
        let iwad = WadFile::open(iwad.as_ref())?;
        let files = files.iter().map(|it| WadFile::open(it.as_ref()));
        let list = LoadList::new(iwad, files.collect::<Result<_, _>>()?);
        let mut resources = Self::new();
        resources.game_conf = list.conf;
        if let Some(shared) = list.shared {
            resources.mount_file(shared)?;
        }
        let base = resources.mount_file(list.iwad)?;
        resources.base = Some(base);
        let profile = resources.require_iwad_profile(base)?;
        if profile.shareware && !list.files.is_empty() {
            return Err(ResourceError::SharewareAddOns);
        }
        for file in list.files {
            resources.mount_file(file)?;
        }
        Ok((resources, profile))
    }

    /// The identity of a mounted base IWAD, or an error naming the WAD no IWAD
    /// adapter recognizes. See the [example](Self).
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
    /// See the [example](Self::load_map).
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

    /// The `COLORMAP` light tables. See the [example](Self::load_map).
    ///
    /// # Errors
    ///
    /// Returns an error when the resolved `COLORMAP` is missing or malformed.
    pub fn decode_game_colormaps(&self) -> Result<ColormapSet, ResourceError> {
        self.decode_colormaps(self.require("COLORMAP")?)
    }

    /// The `ANIMATED` definitions, when the lump is present and read by
    /// `profile`.
    ///
    /// # Errors
    ///
    /// Returns a decode error for a malformed lump read by the profile.
    ///
    /// ```
    /// use redlink_resources::ResourceStore;
    /// use redlink_definitions::{CompatLevel, CompatibilityProfile, GameFamily};
    ///
    /// let store = ResourceStore::new();
    /// let profile = CompatibilityProfile::new(GameFamily::Doom, CompatLevel::Boom);
    /// assert!(store.decode_animated_definitions(profile)?.is_none());
    /// # Ok::<(), redlink_resources::ResourceError>(())
    /// ```
    pub fn decode_animated_definitions(
        &self,
        profile: CompatibilityProfile,
    ) -> Result<Option<Vec<AnimatedDefinition>>, ResourceError> {
        self.find_definitions("ANIMATED", profile)?
            .map(|id| self.decode_animated(id))
            .transpose()
    }

    /// The switch texture pairs in use, in the order a press searches them.
    ///
    /// They come from the `SWITCHES` lump when it is present and read by
    /// `profile`, and from [`classic_switch_pairs`] otherwise. A pair is left
    /// out unless `textures` has both of its textures. Give the same pairs to
    /// the engine and the renderer, so the switches that click are the ones
    /// that change.
    ///
    /// # Errors
    ///
    /// Returns a decode error for a malformed lump read by the profile.
    ///
    /// ```
    /// use redlink_definitions::CompatibilityProfile;
    /// use redlink_resources::ResourceStore;
    ///
    /// let store = ResourceStore::new();
    /// let textures = store.decode_wall_textures()?;
    /// let pairs =
    ///     store.decode_switch_pairs(CompatibilityProfile::DEFAULT, &textures)?;
    /// // Without mounted textures, no pair is complete.
    /// assert!(pairs.is_empty());
    /// # Ok::<(), redlink_resources::ResourceError>(())
    /// ```
    pub fn decode_switch_pairs(
        &self,
        profile: CompatibilityProfile,
        textures: &WallTextureCatalog,
    ) -> Result<Vec<[LumpName; 2]>, ResourceError> {
        let mut pairs = match self.find_definitions("SWITCHES", profile)? {
            Some(id) => self
                .decode_switches(id)?
                .into_iter()
                .map(|definition| definition.textures)
                .collect(),
            None => classic_switch_pairs(),
        };
        pairs.retain(|pair| {
            pair.iter().all(|&name| textures.height(name).is_some())
        });
        Ok(pairs)
    }

    /// The Boom definition lump `name`, unless `profile` ignores such lumps.
    fn find_definitions(
        &self,
        name: &'static str,
        profile: CompatibilityProfile,
    ) -> Result<Option<crate::ResourceId>, ResourceError> {
        if !profile.has_texture_definition_lumps() {
            return Ok(None);
        }
        self.find_global(name)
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
