//! Finds the picture of a wall or a plane by its name.

use redlink_resources::{
    FlatCatalog, IndexedImage, LumpName, WallTextureCatalog,
};

/// The wall textures and flats of a map. Either can be on any surface: each
/// surface first looks among its own kind. Source: ID24's map additions.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pictures<'a> {
    pub(crate) textures: &'a WallTextureCatalog,
    pub(crate) flats: &'a FlatCatalog,
}

impl<'a> Pictures<'a> {
    pub(crate) fn of_wall(self, name: LumpName) -> Option<&'a IndexedImage> {
        self.textures.get(name).or_else(|| self.flats.get(name))
    }

    pub(crate) fn of_plane(self, name: LumpName) -> Option<&'a IndexedImage> {
        self.flats.get(name).or_else(|| self.textures.get(name))
    }
}
