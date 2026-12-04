//! Decoded map-thing spawn pictures and their static world placements.

use std::collections::HashMap;

use redlink_engine::{
    DoomThingAppearance, DoomThingSpawnHeight, RuntimeLevel, RuntimeThingId,
};
use redlink_render::{RenderError, Renderer, WorldSprite, WorldSpriteImage};
use redlink_resources::{
    IndexedImage, LumpName, MapFormat, Namespace, ResourceStore,
};
use tracing::warn;

use crate::startup::{MaterialTexels, SceneAssets};

struct SpriteImage {
    texels: MaterialTexels,
    offset: [i32; 2],
}

/// Sprite images and placements decoded from recognized static map things.
pub(crate) struct WorldThingSprites {
    images: Vec<SpriteImage>,
    sprites: Vec<(RuntimeThingId, WorldSprite)>,
    uploaded_revision: Option<u64>,
}

impl WorldThingSprites {
    /// Resolves static Doom spawn-state pictures without removing any map
    /// records from `RuntimeLevel` or its retained source snapshot.
    pub(crate) fn decode(
        resources: &ResourceStore,
        level: &RuntimeLevel,
    ) -> Self {
        let mut result = Self {
            images: Vec::new(),
            sprites: Vec::new(),
            uploaded_revision: None,
        };
        if !level
            .source_map()
            .is_some_and(|map| map.format() == MapFormat::Doom)
        {
            // TODO: Add format-specific thing appearance tables before
            // interpreting Hexen, UDMF, Doom 64, or unknown map type IDs.
            return result;
        }
        let mut image_indices = HashMap::<LumpName, u32>::new();
        for thing in level.things() {
            let Some(appearance) =
                redlink_engine::doom_thing_appearance(thing.type_id)
            else {
                continue;
            };
            let name = match LumpName::parse(appearance.sprite_lump) {
                Ok(name) => name,
                Err(error) => {
                    warn!(thing_type = thing.type_id, %error, "invalid built-in map-thing sprite name");
                    continue;
                }
            };
            let image = match image_indices.get(&name).copied() {
                Some(image) => image,
                None => {
                    let Some(id) = resources.find(Namespace::Sprites, name)
                    else {
                        warn!(
                            thing_type = thing.type_id,
                            sprite = name.as_str(),
                            "map-thing spawn sprite is missing"
                        );
                        continue;
                    };
                    let decoded = match resources.decode_picture(id) {
                        Ok(image) => image,
                        Err(error) => {
                            warn!(thing_type = thing.type_id, %error, "map-thing spawn sprite could not be decoded");
                            continue;
                        }
                    };
                    let image_index = match u32::try_from(result.images.len()) {
                        Ok(index) => index,
                        Err(_) => {
                            warn!("too many map-thing spawn sprites");
                            continue;
                        }
                    };
                    result.images.push(SpriteImage::from_image(&decoded));
                    image_indices.insert(name, image_index);
                    image_index
                }
            };
            let Some(sector) = level.sector(thing.sector) else {
                warn!(
                    thing_type = thing.type_id,
                    "map thing has no runtime sector"
                );
                continue;
            };
            let base_height = object_base_height(
                appearance,
                sector.floor_height,
                sector.ceiling_height,
                thing.height,
            );
            let Some(position) =
                world_position(thing.position.x, thing.position.y, base_height)
            else {
                warn!(
                    thing_type = thing.type_id,
                    "map-thing sprite position is outside renderer range"
                );
                continue;
            };
            result.sprites.push((
                thing.id,
                WorldSprite {
                    image,
                    position,
                    light_level: sector.light_level,
                },
            ));
        }
        result
    }

    /// Uploads the indexed sprite atlas, using the same lit palette as walls.
    pub(crate) fn upload(
        &mut self,
        renderer: &mut Renderer<'_>,
        assets: &SceneAssets,
    ) -> Result<(), RenderError> {
        let images: Vec<_> = self
            .images
            .iter()
            .map(|image| WorldSpriteImage {
                width: u32::from(image.texels.width),
                height: u32::from(image.texels.height),
                offset: image.offset,
                texels: &image.texels.texels,
            })
            .collect();
        renderer.set_world_sprite_images(
            &images,
            &assets.colormap,
            assets.colormap_rows,
        )?;
        renderer.set_world_sprites(
            &self.sprites.iter().map(|(_, sprite)| *sprite).collect::<Vec<_>>(),
        )?;
        self.uploaded_revision = Some(0);
        Ok(())
    }

    /// Removes collected map pickups from the world-sprite instance buffer.
    pub(crate) fn sync(
        &mut self,
        level: &RuntimeLevel,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), RenderError> {
        let revision = level.thing_pickup_revision();
        if self.uploaded_revision == Some(revision) {
            return Ok(());
        }
        let visible = self
            .sprites
            .iter()
            .filter(|(id, _)| !level.thing_collected(*id))
            .map(|(_, sprite)| *sprite)
            .collect::<Vec<_>>();
        renderer.set_world_sprites(&visible)?;
        self.uploaded_revision = Some(revision);
        Ok(())
    }
}

impl SpriteImage {
    fn from_image(image: &IndexedImage) -> Self {
        Self {
            texels: MaterialTexels::from_image(image),
            offset: [i32::from(image.left_offset), i32::from(image.top_offset)],
        }
    }
}

fn world_position(x: f64, map_y: f64, height: f64) -> Option<[f32; 3]> {
    let position = [x, height, -map_y];
    let [x, y, z] = position.map(|value| value as f32);
    (x.is_finite() && y.is_finite() && z.is_finite()).then_some([x, y, z])
}

fn object_base_height(
    appearance: DoomThingAppearance,
    floor_height: f64,
    ceiling_height: f64,
    thing_height: f64,
) -> f64 {
    match appearance.spawn_height {
        DoomThingSpawnHeight::Floor => floor_height + thing_height,
        DoomThingSpawnHeight::Ceiling { object_height } => {
            ceiling_height - f64::from(object_height) - thing_height
        }
    }
}

#[cfg(test)]
mod tests;
