//! Decoded map-thing spawn pictures and their world placements.

use std::collections::{HashMap, HashSet};

use glam::Vec3;
use redlink_engine::{
    DoomThingSpawnHeight, RuntimeLevel, RuntimeSectorId, RuntimeThingId,
};
use redlink_render::{
    RenderError, Renderer, VERTICAL_FOV_DEGREES, WorldSprite, WorldSpriteImage,
};
use redlink_resources::{
    IndexedImage, LumpName, MapFormat, Namespace, Palette, ResourceStore,
};
use tracing::warn;

use crate::startup::{MaterialTexels, SceneAssets};

struct SpriteImage {
    texels: MaterialTexels,
    offset: [i32; 2],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct SpriteFrame {
    image: u32,
    duration_tics: u8,
}

struct ThingPlacement {
    id: RuntimeThingId,
    sector: RuntimeSectorId,
    spawn_height: DoomThingSpawnHeight,
    thing_height: f64,
    sprite: WorldSprite,
    frames: Vec<SpriteFrame>,
}

pub(crate) struct ThingFrame<'a> {
    pub(crate) camera_position: [f32; 3],
    pub(crate) camera_forward: [f32; 3],
    /// Scene view size, whose aspect sets the projection.
    pub(crate) viewport: (u32, u32),
    pub(crate) plane_heights: &'a [f32],
}

impl ThingPlacement {
    fn image_at(&self, level_tics: u32) -> u32 {
        image_for_tick(&self.frames, self.sprite.image, level_tics)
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

/// Sprite images and placements decoded from recognized map things.
pub(crate) struct WorldThingSprites {
    images: Vec<SpriteImage>,
    placements: Vec<ThingPlacement>,
    uploaded_revision: Option<u64>,
    uploaded_frames: Vec<u32>,
    uploaded_visibility: Vec<bool>,
    uploaded_positions: Vec<[f32; 3]>,
    uploaded_light_levels: Vec<i32>,
    next_positions: Vec<[f32; 3]>,
    next_light_levels: Vec<i32>,
}

impl WorldThingSprites {
    /// Resolves Doom spawn-state pictures without removing any map
    /// records from `RuntimeLevel` or its retained source snapshot.
    pub(crate) fn decode(
        resources: &ResourceStore,
        level: &RuntimeLevel,
        palette: &Palette,
    ) -> Self {
        let mut result = Self {
            images: Vec::new(),
            placements: Vec::new(),
            uploaded_revision: None,
            uploaded_frames: Vec::new(),
            uploaded_visibility: Vec::new(),
            uploaded_positions: Vec::new(),
            uploaded_light_levels: Vec::new(),
            next_positions: Vec::new(),
            next_light_levels: Vec::new(),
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
                thing.type_id,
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
                            thing.type_id,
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
                },
                frames,
            });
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
        self.uploaded_frames = self
            .placements
            .iter()
            .map(|placement| placement.image_at(0))
            .collect();
        self.uploaded_visibility = vec![true; self.placements.len()];
        self.uploaded_positions = self
            .placements
            .iter()
            .map(|placement| placement.sprite.position)
            .collect();
        renderer.set_world_sprites(&self.sprites_at(
            0,
            None,
            &self.uploaded_visibility,
            &self.uploaded_positions,
            &self.uploaded_light_levels,
        ))?;
        self.uploaded_revision = Some(0);
        Ok(())
    }

    /// Advances spawn pictures and hides collected map pickups.
    pub(crate) fn sync(
        &mut self,
        level: &RuntimeLevel,
        level_tics: u32,
        frame: ThingFrame<'_>,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), RenderError> {
        let revision = level.thing_pickup_revision();
        let frame_images = self
            .placements
            .iter()
            .map(|placement| placement.image_at(level_tics))
            .collect::<Vec<_>>();
        self.next_positions.clear();
        self.next_positions.extend(self.placements.iter().map(|placement| {
            placement.position_at(level, frame.plane_heights)
        }));
        collect_light_levels(
            self.placements.iter().map(|placement| {
                (placement.sector, placement.sprite.light_level)
            }),
            |sector| level.sector(sector).map(|sector| sector.light_level),
            &mut self.next_light_levels,
        );
        let positions = &self.next_positions;
        let light_levels = &self.next_light_levels;
        let visibility = frame_images
            .iter()
            .zip(positions)
            .map(|(image, position)| {
                let Some(image) = usize::try_from(*image)
                    .ok()
                    .and_then(|image| self.images.get(image))
                else {
                    return true;
                };
                sprite_in_view(
                    *position,
                    u32::from(image.texels.width),
                    u32::from(image.texels.height),
                    image.offset,
                    frame.camera_position,
                    frame.camera_forward,
                    frame.viewport,
                )
            })
            .collect::<Vec<_>>();
        if self.uploaded_revision == Some(revision)
            && self.uploaded_frames == frame_images
            && self.uploaded_visibility == visibility
            && self.uploaded_positions.as_slice() == positions.as_slice()
            && self.uploaded_light_levels.as_slice() == light_levels.as_slice()
        {
            self.next_positions.clear();
            return Ok(());
        }
        let visible = self.sprites_at(
            level_tics,
            Some(level),
            &visibility,
            positions,
            light_levels,
        );
        renderer.set_world_sprites(&visible)?;
        self.uploaded_revision = Some(revision);
        self.uploaded_frames = frame_images;
        self.uploaded_visibility = visibility;
        std::mem::swap(&mut self.uploaded_positions, &mut self.next_positions);
        std::mem::swap(
            &mut self.uploaded_light_levels,
            &mut self.next_light_levels,
        );
        Ok(())
    }

    fn sprites_at(
        &self,
        level_tics: u32,
        level: Option<&RuntimeLevel>,
        visibility: &[bool],
        positions: &[[f32; 3]],
        light_levels: &[i32],
    ) -> Vec<WorldSprite> {
        self.placements
            .iter()
            .enumerate()
            .filter(|(index, placement)| {
                visibility.get(*index).copied().unwrap_or(true)
                    && level.is_none_or(|level| {
                        level.thing_spawned(placement.id)
                            && !level.thing_collected(placement.id)
                    })
            })
            .map(|(index, placement)| WorldSprite {
                image: placement.image_at(level_tics),
                position: positions
                    .get(index)
                    .copied()
                    .unwrap_or(placement.sprite.position),
                light_level: light_levels
                    .get(index)
                    .copied()
                    .unwrap_or(placement.sprite.light_level),
            })
            .collect()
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
    viewport: (u32, u32),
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
    let tangent_y = (VERTICAL_FOV_DEGREES.to_radians() * 0.5).tan();
    let aspect = viewport.0.max(1) as f32 / viewport.1.max(1) as f32;
    let tangent_x = tangent_y * aspect;
    horizontal <= depth * tangent_x + radius * tangent_x.hypot(1.0)
        && vertical <= depth * tangent_y + radius * tangent_y.hypot(1.0)
}

fn resolve_sprite_image(
    resources: &ResourceStore,
    palette: &Palette,
    name: LumpName,
    thing_type: u16,
    image_indices: &mut HashMap<LumpName, u32>,
    missing_images: &mut HashSet<LumpName>,
    images: &mut Vec<SpriteImage>,
) -> Option<u32> {
    if let Some(image) = image_indices.get(&name).copied() {
        return Some(image);
    }
    if missing_images.contains(&name) {
        return None;
    }
    let Some(id) = resources.find(Namespace::Sprites, name) else {
        warn!(
            thing_type,
            sprite = name.as_str(),
            "map-thing spawn sprite is missing"
        );
        missing_images.insert(name);
        return None;
    };
    let decoded = match resources.decode_picture_with_palette(id, palette) {
        Ok(image) => image,
        Err(error) => {
            warn!(thing_type, %error, "map-thing spawn sprite could not be decoded");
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
    image_indices.insert(name, image_index);
    Some(image_index)
}

fn image_for_tick(
    frames: &[SpriteFrame],
    fallback: u32,
    level_tics: u32,
) -> u32 {
    let cycle_tics =
        frames.iter().map(|frame| u32::from(frame.duration_tics)).sum::<u32>();
    if cycle_tics == 0 {
        return fallback;
    }
    let mut tick = level_tics % cycle_tics;
    for frame in frames {
        let duration = u32::from(frame.duration_tics);
        if tick < duration {
            return frame.image;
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
