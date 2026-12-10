//! Decoded map-thing spawn pictures and their world placements.

use std::collections::{HashMap, HashSet};

use glam::Vec3;
use redlink_definitions::actors::{ActorClass, ActorDefinition};
use redlink_engine::{
    DoomThingSpawnHeight, RuntimeActor, RuntimeLevel, RuntimeSectorId,
    RuntimeThingId,
};
use redlink_render::{RenderError, Renderer, WorldSprite, WorldSpriteImage};
use redlink_resources::{
    IndexedImage, LumpName, MapFormat, Namespace, Palette, ResourceStore,
};
use tracing::warn;

use crate::startup::{MaterialTexels, SceneAssets};
use crate::weapon_sprite::WEAPONS;

struct SpriteImage {
    texels: MaterialTexels,
    offset: [i32; 2],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct SpriteFrame {
    image: u32,
    duration_tics: u8,
    bright: bool,
}

/// Light level that draws a sprite at full brightness.
const FULL_BRIGHT: i32 = 255;

struct ThingPlacement {
    id: RuntimeThingId,
    sector: RuntimeSectorId,
    spawn_height: DoomThingSpawnHeight,
    thing_height: f64,
    sprite: WorldSprite,
    bright: bool,
    frames: Vec<SpriteFrame>,
}

/// What an actor's sprite images are resolved for: its class, or the editor
/// number of a monster without states, which shows one idle frame.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum ActorImagesKey {
    Class(ActorClass),
    EditorNumber(u16),
}

/// The eight rotations of one actor sprite frame.
struct ActorFrameImages {
    sprite: &'static str,
    frame: char,
    images: [u32; 8],
}

pub(crate) struct ThingFrame<'a> {
    pub(crate) camera_position: [f32; 3],
    pub(crate) camera_forward: [f32; 3],
    /// Tangents of the scene's horizontal and vertical half view angles.
    pub(crate) view_tangents: [f32; 2],
    pub(crate) plane_heights: &'a [f32],
    /// Fraction of the next world tic elapsed, for drawing moving actors.
    pub(crate) interpolation_alpha: f64,
}

impl ThingPlacement {
    /// The spawn-cycle picture at `level_tics`, in `light_level` unless the
    /// picture is bright.
    fn sprite_at(&self, level_tics: u32, light_level: i32) -> WorldSprite {
        let fallback = SpriteFrame {
            image: self.sprite.image,
            duration_tics: 0,
            bright: self.bright,
        };
        let frame = frame_for_tick(&self.frames, fallback, level_tics);
        WorldSprite {
            image: frame.image,
            light_level: if frame.bright { FULL_BRIGHT } else { light_level },
            ..self.sprite
        }
    }

    fn position_at(
        &self,
        level: &RuntimeLevel,
        plane_heights: &[f32],
    ) -> [f32; 3] {
        let Some(sector) = level.sector(self.sector) else {
            return self.sprite.position;
        };
        let heights = self
            .sector
            .index()
            .checked_mul(2)
            .and_then(|floor| {
                floor.checked_add(1).map(|ceiling| (floor, ceiling))
            })
            .and_then(|(floor, ceiling)| {
                Some((*plane_heights.get(floor)?, *plane_heights.get(ceiling)?))
            });
        let (floor_height, ceiling_height) = heights.map_or(
            (sector.floor_height, sector.ceiling_height),
            |(floor, ceiling)| (f64::from(floor), f64::from(ceiling)),
        );
        let height = object_base_height(
            self.spawn_height,
            floor_height,
            ceiling_height,
            self.thing_height,
        );
        world_position(
            f64::from(self.sprite.position[0]),
            -f64::from(self.sprite.position[2]),
            height,
        )
        .unwrap_or(self.sprite.position)
    }
}

fn direction_index(actor_angle: u16, toward_camera: f64) -> usize {
    let relative =
        (toward_camera - f64::from(actor_angle) + 22.5).rem_euclid(360.0);
    (relative / 45.0).floor() as usize
}

/// Sprite images and placements decoded from recognized map things, and
/// the images of every actor class the level can show.
pub(crate) struct WorldThingSprites {
    images: Vec<SpriteImage>,
    placements: Vec<ThingPlacement>,
    /// Rotations of every sprite frame an actor's states show, spawn first.
    actor_images: HashMap<ActorImagesKey, Vec<ActorFrameImages>>,
    uploaded: Vec<WorldSprite>,
    next: Vec<WorldSprite>,
    light_levels: Vec<i32>,
}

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
            light_levels: Vec::new(),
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
            });
        }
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
        self.uploaded = self
            .placements
            .iter()
            .map(|placement| {
                placement.sprite_at(0, placement.sprite.light_level)
            })
            .collect();
        renderer.set_world_sprites(&self.uploaded)
    }

    /// Advances spawn pictures, hides collected map pickups and draws every
    /// live actor, including those spawned during play.
    pub(crate) fn sync(
        &mut self,
        level: &RuntimeLevel,
        level_tics: u32,
        frame: ThingFrame<'_>,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), RenderError> {
        let mut next = std::mem::take(&mut self.next);
        next.clear();
        collect_light_levels(
            self.placements.iter().map(|placement| {
                (placement.sector, placement.sprite.light_level)
            }),
            |sector| level.sector(sector).map(|sector| sector.light_level),
            &mut self.light_levels,
        );
        for (placement, light_level) in
            self.placements.iter().zip(&self.light_levels)
        {
            if !level.thing_spawned(placement.id)
                || level.thing_collected(placement.id)
            {
                continue;
            }
            let sprite = WorldSprite {
                position: placement.position_at(level, frame.plane_heights),
                ..placement.sprite_at(level_tics, *light_level)
            };
            if self.in_view(&sprite, &frame) {
                next.push(sprite);
            }
        }
        for actor in level.actors() {
            if let Some(sprite) = self.actor_sprite(level, actor, &frame)
                && self.in_view(&sprite, &frame)
            {
                next.push(sprite);
            }
        }
        if next == self.uploaded {
            self.next = next;
            return Ok(());
        }
        renderer.set_world_sprites(&next)?;
        self.next = std::mem::replace(&mut self.uploaded, next);
        Ok(())
    }

    /// An actor's sprite: its state's frame, rotated toward the camera, at
    /// its interpolated pose and in its sector's light unless the state is
    /// bright.
    fn actor_sprite(
        &self,
        level: &RuntimeLevel,
        actor: &RuntimeActor,
        frame: &ThingFrame<'_>,
    ) -> Option<WorldSprite> {
        let state = actor.state();
        if state.is_some_and(|state| state.definition().flags.no_sector) {
            return None;
        }
        let key = match state {
            Some(state) => ActorImagesKey::Class(state.definition().class),
            None => ActorImagesKey::EditorNumber(actor.type_id()?),
        };
        let frames = self.actor_images.get(&key)?;
        let images = state
            .and_then(|state| state.sprite_frame())
            .and_then(|(sprite, letter)| {
                frames.iter().find(|images| {
                    images.sprite == sprite && images.frame == letter
                })
            })
            .or_else(|| frames.first())?;
        let (position, feet_z) =
            actor.interpolated_pose(frame.interpolation_alpha);
        let dx = f64::from(frame.camera_position[0]) - position.x;
        let dy = -f64::from(frame.camera_position[2]) - position.y;
        let toward_camera = dy.atan2(dx).to_degrees();
        let direction = direction_index(actor.angle_degrees(), toward_camera);
        let light_level = if state.is_some_and(|state| state.is_bright()) {
            FULL_BRIGHT
        } else {
            let sector = level.point_sector(actor.position()).ok()?;
            level.sector(sector)?.light_level
        };
        Some(WorldSprite {
            image: *images.images.get(direction)?,
            position: world_position(position.x, position.y, feet_z)?,
            light_level,
            fuzz: state.is_some_and(|state| state.definition().flags.shadow),
        })
    }

    fn in_view(&self, sprite: &WorldSprite, frame: &ThingFrame<'_>) -> bool {
        let Some(image) = usize::try_from(sprite.image)
            .ok()
            .and_then(|image| self.images.get(image))
        else {
            return true;
        };
        sprite_in_view(
            sprite.position,
            u32::from(image.texels.width),
            u32::from(image.texels.height),
            image.offset,
            frame.camera_position,
            frame.camera_forward,
            frame.view_tangents,
        )
    }
}

fn collect_light_levels<S: Copy>(
    placements: impl IntoIterator<Item = (S, i32)>,
    mut sector_light: impl FnMut(S) -> Option<i32>,
    output: &mut Vec<i32>,
) {
    output.clear();
    output.extend(
        placements
            .into_iter()
            .map(|(sector, captured)| sector_light(sector).unwrap_or(captured)),
    );
}

fn sprite_in_view(
    anchor: [f32; 3],
    width: u32,
    height: u32,
    offset: [i32; 2],
    camera_position: [f32; 3],
    camera_forward: [f32; 3],
    view_tangents: [f32; 2],
) -> bool {
    let anchor = Vec3::from_array(anchor);
    let camera_position = Vec3::from_array(camera_position);
    let Some(forward) = Vec3::from_array(camera_forward).try_normalize() else {
        return true;
    };
    if !anchor.is_finite() || !camera_position.is_finite() {
        return true;
    }
    let right = Vec3::new(-forward.z, 0.0, forward.x)
        .try_normalize()
        .unwrap_or(Vec3::Z);
    let up = right.cross(forward).try_normalize().unwrap_or(Vec3::Y);
    let half_width = width as f32 * 0.5;
    let half_height = height as f32 * 0.5;
    let center = anchor
        + right * (half_width - offset[0] as f32)
        + Vec3::Y * (offset[1] as f32 - half_height);
    let radius = half_width.hypot(half_height);
    let relative = center - camera_position;
    let depth = relative.dot(forward);
    let horizontal = relative.dot(right).abs();
    let vertical = relative.dot(up).abs();
    if !depth.is_finite() || !horizontal.is_finite() || !vertical.is_finite() {
        return true;
    }
    if depth + radius < 1.0 || depth - radius > 32_768.0 {
        return false;
    }
    let [tangent_x, tangent_y] = view_tangents;
    horizontal <= depth * tangent_x + radius * tangent_x.hypot(1.0)
        && vertical <= depth * tangent_y + radius * tangent_y.hypot(1.0)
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
fn thing_sprite_frame(editor_number: u16) -> Option<(&'static str, char)> {
    let appearance = redlink_engine::doom_thing_appearance(editor_number)?;
    let lump = appearance
        .sprite_frames
        .first()
        .map_or(appearance.sprite_lump, |frame| frame.sprite_lump);
    Some((lump.get(..4)?, lump.chars().nth(4)?))
}

/// Sprite frames an actor's states show, in state order without repeats.
fn actor_sprite_frames(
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

fn resolve_monster_images(
    resources: &ResourceStore,
    palette: &Palette,
    (sprite, frame): (&str, char),
    thing_type: Option<u16>,
    image_indices: &mut HashMap<(LumpName, bool), u32>,
    missing_images: &mut HashSet<LumpName>,
    images: &mut Vec<SpriteImage>,
) -> Option<[u32; 8]> {
    if let Some(name) = LumpName::parse(&format!("{sprite}{frame}0"))
        .ok()
        .filter(|name| resources.find(Namespace::Sprites, *name).is_some())
    {
        let image = resolve_sprite_image(
            resources,
            palette,
            name,
            thing_type,
            image_indices,
            missing_images,
            images,
        )?;
        return Some([image; 8]);
    }
    let mut directions = Vec::with_capacity(8);
    for direction in 1_u8..=8 {
        let direct = format!("{}{frame}{direction}", sprite);
        let direct = LumpName::parse(&direct)
            .ok()
            .filter(|name| resources.find(Namespace::Sprites, *name).is_some());
        let alias = match direction {
            2 => Some((format!("{}{frame}2{frame}8", sprite), false)),
            8 => Some((format!("{}{frame}2{frame}8", sprite), true)),
            3 => Some((format!("{}{frame}3{frame}7", sprite), false)),
            7 => Some((format!("{}{frame}3{frame}7", sprite), true)),
            4 => Some((format!("{}{frame}4{frame}6", sprite), false)),
            6 => Some((format!("{}{frame}4{frame}6", sprite), true)),
            _ => None,
        }
        .and_then(|(name, flipped)| {
            LumpName::parse(&name)
                .ok()
                .filter(|name| {
                    resources.find(Namespace::Sprites, *name).is_some()
                })
                .map(|name| (name, flipped))
        });
        let (name, flipped) = if let Some(name) = direct {
            (name, false)
        } else if let Some(alias) = alias {
            alias
        } else {
            let fallback = format!("{}{frame}1", sprite);
            (LumpName::parse(&fallback).ok()?, false)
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

fn mirror_sprite_image(image: &SpriteImage) -> Option<SpriteImage> {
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

fn frame_for_tick(
    frames: &[SpriteFrame],
    fallback: SpriteFrame,
    level_tics: u32,
) -> SpriteFrame {
    let cycle_tics =
        frames.iter().map(|frame| u32::from(frame.duration_tics)).sum::<u32>();
    if cycle_tics == 0 {
        return fallback;
    }
    let mut tick = level_tics % cycle_tics;
    for frame in frames {
        let duration = u32::from(frame.duration_tics);
        if tick < duration {
            return *frame;
        }
        tick -= duration;
    }
    fallback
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
    spawn_height: DoomThingSpawnHeight,
    floor_height: f64,
    ceiling_height: f64,
    thing_height: f64,
) -> f64 {
    match spawn_height {
        DoomThingSpawnHeight::Floor => floor_height + thing_height,
        DoomThingSpawnHeight::Ceiling { object_height } => {
            ceiling_height - f64::from(object_height) - thing_height
        }
    }
}

#[cfg(test)]
mod tests;
