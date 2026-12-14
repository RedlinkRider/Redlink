//! Decoding the sprites of a level's things and actors when it loads.

use std::collections::{HashMap, HashSet};

use redlink_definitions::actors::{ActorClass, ActorDefinition};
use redlink_engine::{MapPoint, RuntimeLevel};
use redlink_render::{MaterialTexels, WorldSprite};
use redlink_resources::{
    IndexedImage, LumpName, MapFormat, Namespace, Palette, ResourceStore,
};
use tracing::warn;

use super::{
    ActorFrameImages, ActorImagesKey, SpriteFrame, SpriteImage,
    THING_CELL_SIZE, ThingCell, ThingPlacement, WorldThingSprites,
    object_base_height, world_position,
};
use crate::weapon_sprite::WEAPONS;

impl WorldThingSprites {
    /// Resolves Doom spawn-state pictures without removing any map
    /// records from `RuntimeLevel` or its retained source snapshot, and the
    /// pictures of the level's actors and the missiles they fire.
    pub(crate) fn decode(
        resources: &ResourceStore,
        level: &RuntimeLevel,
        palette: &Palette,
    ) -> Self {
        let mut result = Self {
            images: Vec::new(),
            placements: Vec::new(),
            actor_images: HashMap::new(),
            uploaded: Vec::new(),
            next: Vec::new(),
            cells: Vec::new(),
            reach: 0.0,
        };
        if !level
            .source_map()
            .is_some_and(|map| map.format() == MapFormat::Doom)
        {
            // TODO: Add format-specific thing appearance tables before
            // interpreting Hexen, UDMF, Doom 64, or unknown map type IDs.
            return result;
        }
        let mut image_indices = HashMap::<(LumpName, bool), u32>::new();
        let mut missing_images = HashSet::<LumpName>::new();
        for thing in level.things() {
            let Some(appearance) =
                redlink_engine::doom_thing_appearance(thing.type_id)
            else {
                continue;
            };
            let first_sprite = appearance
                .sprite_frames
                .first()
                .map_or(appearance.sprite_lump, |frame| frame.sprite_lump);
            let name = match LumpName::parse(first_sprite) {
                Ok(name) => name,
                Err(error) => {
                    warn!(thing_type = thing.type_id, %error, "invalid built-in map-thing sprite name");
                    continue;
                }
            };
            let Some(image) = resolve_sprite_image(
                resources,
                palette,
                name,
                Some(thing.type_id),
                &mut image_indices,
                &mut missing_images,
                &mut result.images,
            ) else {
                continue;
            };
            let frames = appearance
                .sprite_frames
                .iter()
                .map(|frame| {
                    let frame_image = match LumpName::parse(frame.sprite_lump)
                    {
                        Ok(name) => resolve_sprite_image(
                            resources,
                            palette,
                            name,
                            Some(thing.type_id),
                            &mut image_indices,
                            &mut missing_images,
                            &mut result.images,
                        )
                        .unwrap_or(image),
                        Err(error) => {
                            warn!(thing_type = thing.type_id, %error, "invalid built-in map-thing animation sprite name");
                            image
                        }
                    };
                    SpriteFrame {
                        image: frame_image,
                        duration_tics: frame.duration_tics,
                        bright: frame.bright,
                    }
                })
                .collect();
            let Some(sector) = level.sector(thing.sector) else {
                warn!(
                    thing_type = thing.type_id,
                    "map thing has no runtime sector"
                );
                continue;
            };
            let base_height = object_base_height(
                appearance.spawn_height,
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
            result.placements.push(ThingPlacement {
                id: thing.id,
                sector: thing.sector,
                spawn_height: appearance.spawn_height,
                thing_height: thing.height,
                sprite: WorldSprite {
                    image,
                    position,
                    light_level: sector.light_level,
                    fuzz: false,
                },
                bright: appearance.bright,
                frames,
                cell: 0,
            });
        }
        result.group_placements();
        let weapon_effects = WEAPONS
            .iter()
            .flat_map(|weapon| weapon.definition().spawned_classes())
            .chain([ActorClass::TeleportFog])
            .map(ActorImagesKey::Class);
        let actor_keys = level.actors().flat_map(|actor| -> Vec<_> {
            match actor.state() {
                Some(state) => {
                    let definition = state.definition();
                    std::iter::once(definition.class)
                        .chain(definition.spawned_classes())
                        .map(ActorImagesKey::Class)
                        .chain(
                            definition
                                .drop_item
                                .map(ActorImagesKey::EditorNumber),
                        )
                        .collect()
                }
                None => actor
                    .type_id()
                    .map(ActorImagesKey::EditorNumber)
                    .into_iter()
                    .collect(),
            }
        });
        for key in weapon_effects.chain(actor_keys) {
            if result.actor_images.contains_key(&key) {
                continue;
            }
            let images = resolve_actor_images(
                resources,
                palette,
                key,
                &mut image_indices,
                &mut missing_images,
                &mut result.images,
            );
            result.actor_images.insert(key, images);
        }
        result
    }

    /// Assigns every placement its cell.
    fn group_placements(&mut self) {
        let mut indices = HashMap::new();
        for placement in &mut self.placements {
            let point = placement.point();
            let [x, y] = [point.x, point.y]
                .map(|value| (value / THING_CELL_SIZE).floor());
            placement.cell =
                *indices.entry([x as i32, y as i32]).or_insert_with(|| {
                    self.cells.push(ThingCell {
                        center: MapPoint {
                            x: (x + 0.5) * THING_CELL_SIZE,
                            y: (y + 0.5) * THING_CELL_SIZE,
                        },
                        in_view: true,
                    });
                    self.cells.len() - 1
                });
        }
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

fn resolve_sprite_image(
    resources: &ResourceStore,
    palette: &Palette,
    name: LumpName,
    thing_type: Option<u16>,
    image_indices: &mut HashMap<(LumpName, bool), u32>,
    missing_images: &mut HashSet<LumpName>,
    images: &mut Vec<SpriteImage>,
) -> Option<u32> {
    if let Some(image) = image_indices.get(&(name, false)).copied() {
        return Some(image);
    }
    if missing_images.contains(&name) {
        return None;
    }
    let Some(id) = resources.find(Namespace::Sprites, name) else {
        warn!(
            thing_type = ?thing_type,
            sprite = name.as_str(),
            "map-thing spawn sprite is missing"
        );
        missing_images.insert(name);
        return None;
    };
    let decoded = match resources.decode_picture_with_palette(id, palette) {
        Ok(image) => image,
        Err(error) => {
            warn!(thing_type = ?thing_type, %error, "map-thing spawn sprite could not be decoded");
            missing_images.insert(name);
            return None;
        }
    };
    let image_index = match u32::try_from(images.len()) {
        Ok(index) => index,
        Err(_) => {
            warn!("too many map-thing spawn sprites");
            return None;
        }
    };
    images.push(SpriteImage::from_image(&decoded));
    image_indices.insert((name, false), image_index);
    Some(image_index)
}

/// The rotations of every sprite frame an actor shows.
fn resolve_actor_images(
    resources: &ResourceStore,
    palette: &Palette,
    key: ActorImagesKey,
    image_indices: &mut HashMap<(LumpName, bool), u32>,
    missing_images: &mut HashSet<LumpName>,
    images: &mut Vec<SpriteImage>,
) -> Vec<ActorFrameImages> {
    let (sprite_frames, thing_type) = match key {
        ActorImagesKey::Class(class) => {
            let definition = class.definition();
            (actor_sprite_frames(definition), definition.editor_number)
        }
        ActorImagesKey::EditorNumber(editor_number) => (
            redlink_engine::doom_monster_definition(editor_number)
                .map(|definition| (definition.sprite, definition.frame))
                .or_else(|| thing_sprite_frame(editor_number))
                .into_iter()
                .collect(),
            Some(editor_number),
        ),
    };
    sprite_frames
        .into_iter()
        .filter_map(|(sprite, frame)| {
            let rotations = resolve_monster_images(
                resources,
                palette,
                (sprite, frame),
                thing_type,
                image_indices,
                missing_images,
                images,
            )?;
            Some(ActorFrameImages { sprite, frame, images: rotations })
        })
        .collect()
}

/// The sprite and frame of a map thing's first picture, such as the item a
/// killed monster drops.
pub(super) fn thing_sprite_frame(
    editor_number: u16,
) -> Option<(&'static str, char)> {
    let appearance = redlink_engine::doom_thing_appearance(editor_number)?;
    let lump = appearance
        .sprite_frames
        .first()
        .map_or(appearance.sprite_lump, |frame| frame.sprite_lump);
    Some((lump.get(..4)?, lump.chars().nth(4)?))
}

/// Sprite frames an actor's states show, in state order without repeats.
pub(super) fn actor_sprite_frames(
    definition: &ActorDefinition,
) -> Vec<(&'static str, char)> {
    let mut frames = Vec::new();
    for states in
        definition.states.sequences().flat_map(|sequence| sequence.states)
    {
        for frame in states.frames.chars() {
            if !frames.contains(&(states.sprite, frame)) {
                frames.push((states.sprite, frame));
            }
        }
    }
    frames
}

pub(super) fn resolve_monster_images(
    resources: &ResourceStore,
    palette: &Palette,
    (sprite, frame): (&str, char),
    thing_type: Option<u16>,
    image_indices: &mut HashMap<(LumpName, bool), u32>,
    missing_images: &mut HashSet<LumpName>,
    images: &mut Vec<SpriteImage>,
) -> Option<[u32; 8]> {
    let mut directions = Vec::with_capacity(8);
    for direction in 1_u8..=8 {
        // A frame that lacks a rotation shows another of its own.
        let found = std::iter::once(direction)
            .chain(1..=8)
            .find_map(|from| resources.sprite_rotation(sprite, frame, from));
        let (name, flipped) = match found {
            Some(found) => (found.lump, found.flipped),
            // Reported missing by name below.
            None => {
                (LumpName::parse(&format!("{sprite}{frame}1")).ok()?, false)
            }
        };
        let image = resolve_sprite_image(
            resources,
            palette,
            name,
            thing_type,
            image_indices,
            missing_images,
            images,
        )?;
        let image = if flipped {
            resolve_mirrored_sprite_image(name, image, image_indices, images)?
        } else {
            image
        };
        directions.push(image);
    }
    directions.try_into().ok()
}

fn resolve_mirrored_sprite_image(
    name: LumpName,
    source: u32,
    image_indices: &mut HashMap<(LumpName, bool), u32>,
    images: &mut Vec<SpriteImage>,
) -> Option<u32> {
    if let Some(image) = image_indices.get(&(name, true)).copied() {
        return Some(image);
    }
    let source_index = usize::try_from(source).ok()?;
    let source = images.get(source_index)?;
    let mirrored = mirror_sprite_image(source)?;
    let image_index = u32::try_from(images.len()).ok()?;
    images.push(mirrored);
    image_indices.insert((name, true), image_index);
    Some(image_index)
}

pub(super) fn mirror_sprite_image(image: &SpriteImage) -> Option<SpriteImage> {
    let width = usize::from(image.texels.width);
    let row_bytes = width.checked_mul(2).filter(|bytes| *bytes != 0)?;
    let source = &image.texels.texels;
    if !source.len().is_multiple_of(row_bytes) {
        return None;
    }
    let mut texels = Vec::with_capacity(source.len());
    for row in source.chunks_exact(row_bytes) {
        for pixel in row.as_chunks::<2>().0.iter().rev() {
            texels.extend_from_slice(pixel);
        }
    }
    Some(SpriteImage {
        texels: MaterialTexels {
            width: image.texels.width,
            height: image.texels.height,
            texels,
        },
        offset: [
            i32::from(image.texels.width) - image.offset[0],
            image.offset[1],
        ],
    })
}
