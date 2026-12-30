//! Decoded map-thing spawn pictures and their world placements.

mod decode;

use std::collections::HashMap;

use glam::Vec3;
use redlink_definitions::ActorDefinition;
use redlink_definitions::actors::ActorClass;
use redlink_engine::{
    MapPoint, RuntimeActor, RuntimeLevel, RuntimeSectorId, RuntimeThingId,
};
use redlink_render::mesh::WaterView;
use redlink_render::{CameraPose, MaterialTexels, SceneAssets};
use redlink_render::{RenderError, Renderer, WorldSprite, WorldSpriteImage};
use redlink_resources::{LumpName, Translucency};
use tracing::warn;

use crate::SectorColormaps;
use crate::deep_water::lighting_sector;

struct SpriteImage {
    texels: MaterialTexels,
    /// The high-resolution picture to draw at the size of the ordinary one.
    detailed: Option<MaterialTexels>,
    offset: [i32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct SpriteFrame {
    /// Its picture from each of the eight directions.
    images: [u32; 8],
    duration_tics: u32,
    bright: bool,
    translucency: Option<Translucency>,
}

/// Light level that draws a sprite at full brightness.
const FULL_BRIGHT: i32 = 255;

struct ThingPlacement {
    id: RuntimeThingId,
    sector: RuntimeSectorId,
    definition: &'static ActorDefinition,
    thing_height: f64,
    /// Where the thing faces.
    angle_degrees: u16,
    /// The first picture, as seen from the front.
    sprite: WorldSprite,
    images: [u32; 8],
    bright: bool,
    frames: Vec<SpriteFrame>,
    /// Index into [`WorldThingSprites::cells`].
    cell: usize,
}

/// Map units along a side of a [`ThingCell`].
const THING_CELL_SIZE: f64 = 256.0;

/// A square of the map whose placements enter and leave the view together.
struct ThingCell {
    center: MapPoint,
    in_view: bool,
}

/// The view seen from above: the angle the screen's sides span on the map.
struct OverheadView {
    eye: MapPoint,
    /// Unit view direction, as map X and Y.
    forward: [f64; 2],
    /// Tangent of half the angle; `None` when a steep view shows all around.
    tangent: Option<f64>,
}

impl OverheadView {
    fn new(frame: &ThingFrame<'_>) -> Self {
        let [x, height, z] = frame.camera.forward.map(f64::from);
        let [tangent_x, tangent_y] = frame.view_tangents.map(f64::from);
        let level = x.hypot(z);
        // A pitched view reaches farther round at its top or bottom edge.
        let depth = level - tangent_y * height.abs();
        Self {
            eye: frame.eye(),
            forward: [x / level, -z / level],
            tangent: (depth > 0.0).then(|| tangent_x / depth),
        }
    }

    /// Which of its eight pictures a sprite at `point` that faces
    /// `angle_degrees` shows. Source: `R_ProjectSprite`.
    fn direction(&self, point: MapPoint, angle_degrees: u16) -> usize {
        let (x, y) = (self.eye.x - point.x, self.eye.y - point.y);
        direction_index(angle_degrees, y.atan2(x).to_degrees())
    }

    /// Whether anything within `radius` of `point` may be in view.
    fn may_see(&self, point: MapPoint, radius: f64) -> bool {
        let Some(tangent) = self.tangent else { return true };
        let (x, y) = (point.x - self.eye.x, point.y - self.eye.y);
        let ahead = x * self.forward[0] + y * self.forward[1];
        let aside = (x * self.forward[1] - y * self.forward[0]).abs();
        aside <= ahead * tangent + radius * tangent.hypot(1.0)
    }
}

/// What an actor's sprite images are resolved for: its class, or the editor
/// number of an actor without states, which shows its first picture.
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

/// View and sector data for one [`WorldThingSprites::sync`] call.
#[derive(Clone, Copy, Debug)]
pub struct ThingFrame<'a> {
    /// The same renderer-space pose used for the scene.
    pub camera: CameraPose,
    /// Tangents of the scene's horizontal and vertical half view angles.
    pub view_tangents: [f32; 2],
    /// Where the camera is in deep water; see [`water_view`].
    ///
    /// [`water_view`]: crate::water_view
    pub water_view: WaterView,
    /// Interpolated floor and ceiling pairs in sector order.
    pub plane_heights: &'a [f32],
    /// The light each sector is drawn in, by sector index.
    pub sector_lights: &'a [i32],
    /// The colormaps that lines give sectors.
    pub sector_colormaps: &'a SectorColormaps,
    /// Fraction of the next world tic elapsed, for drawing moving actors.
    pub interpolation_alpha: f64,
}

impl ThingFrame<'_> {
    fn light_on_bodies(
        &self,
        level: &RuntimeLevel,
        sector: RuntimeSectorId,
    ) -> Option<i32> {
        let light_of =
            |id: RuntimeSectorId| self.sector_lights.get(id.index()).copied();
        let lit_by = lighting_sector(level, sector, self.water_view);
        level.light_on_bodies(lit_by, light_of)
    }

    /// The first row of the colormap that `sector` is drawn in.
    fn colormap(&self, level: &RuntimeLevel, sector: RuntimeSectorId) -> u32 {
        let sector = level.sector(sector);
        sector.map_or(0, |sector| self.sector_colormaps.first_row(sector))
    }

    fn eye(&self) -> MapPoint {
        MapPoint {
            x: f64::from(self.camera.position[0]),
            y: -f64::from(self.camera.position[2]),
        }
    }
}

impl ThingPlacement {
    /// The spawn-cycle picture at `level_tics` from `direction`, in
    /// `light_level` unless the picture is bright.
    fn sprite_at(
        &self,
        level_tics: u32,
        light_level: i32,
        direction: usize,
    ) -> WorldSprite {
        let fallback = SpriteFrame {
            images: self.images,
            duration_tics: 0,
            bright: self.bright,
            translucency: self.sprite.translucency,
        };
        let frame = frame_for_tick(&self.frames, fallback, level_tics);
        WorldSprite {
            image: frame
                .images
                .get(direction)
                .copied()
                .unwrap_or(self.sprite.image),
            light_level: if frame.bright { FULL_BRIGHT } else { light_level },
            translucency: frame.translucency,
            ..self.sprite
        }
    }

    fn point(&self) -> MapPoint {
        MapPoint {
            x: f64::from(self.sprite.position[0]),
            y: -f64::from(self.sprite.position[2]),
        }
    }

    fn position_and_floor_at(
        &self,
        level: &RuntimeLevel,
        plane_heights: &[f32],
    ) -> ([f32; 3], f32) {
        let Some(sector) = level.sector(self.sector) else {
            return (self.sprite.position, self.sprite.floor_height);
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
        let height = self.definition.feet_z(
            floor_height,
            ceiling_height,
            self.thing_height,
        );
        (
            world_position(
                f64::from(self.sprite.position[0]),
                -f64::from(self.sprite.position[2]),
                height,
            )
            .unwrap_or(self.sprite.position),
            floor_height as f32,
        )
    }
}

fn direction_index(actor_angle: u16, toward_camera: f64) -> usize {
    let relative =
        (toward_camera - f64::from(actor_angle) + 22.5).rem_euclid(360.0);
    (relative / 45.0).floor() as usize
}

/// Sprite images and placements decoded from recognized map things, and
/// the images of every actor class the level can show.
///
/// Things and actors without artwork are not drawn. When the renderer
/// rejects the artwork, a level can still be played without it:
///
/// ```
/// use redlink_engine::World;
/// use redlink_render::{RenderError, Renderer, SceneAssets};
/// use redlink_resources::{Palette, ResourceStore};
/// use redlink_scene::{ThingFrame, WorldThingSprites};
///
/// fn load(
///     store: &ResourceStore,
///     world: &World,
///     palette: &Palette,
///     assets: &SceneAssets,
///     renderer: &mut Renderer<'_>,
/// ) -> Option<WorldThingSprites> {
///     // Warns about each missing or malformed picture.
///     let mut sprites = WorldThingSprites::decode(store, world.level(), palette);
///     match sprites.upload(renderer, assets) {
///         Ok(()) => Some(sprites),
///         Err(error) => {
///             eprintln!("playing without sprites: {error}");
///             None
///         }
///     }
/// }
///
/// fn draw(
///     sprites: &mut WorldThingSprites,
///     world: &World,
///     frame: ThingFrame<'_>,
///     renderer: &mut Renderer<'_>,
/// ) -> Result<(), RenderError> {
///     // After an error the sprites of the last good frame remain.
///     sprites.sync(world.level(), world.movers().level_tics(), frame, renderer)
/// }
/// ```
pub struct WorldThingSprites {
    images: Vec<SpriteImage>,
    placements: Vec<ThingPlacement>,
    /// The pictures of the loose map things, which actors stand for.
    loose: HashMap<RuntimeThingId, ThingPlacement>,
    /// Rotations of every sprite frame an actor's states show, spawn first.
    actor_images: HashMap<ActorImagesKey, Vec<ActorFrameImages>>,
    uploaded: Vec<WorldSprite>,
    next: Vec<WorldSprite>,
    cells: Vec<ThingCell>,
    /// Farthest any image reaches sideways from where its thing stands.
    reach: f64,
    /// How translucent things mix with what is behind them.
    translucency: Translucency,
    /// The same for the tables that single frames name.
    frame_translucencies: HashMap<LumpName, Translucency>,
}

impl std::fmt::Debug for WorldThingSprites {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorldThingSprites")
            .field("images", &self.images.len())
            .field("placements", &self.placements.len())
            .field("uploaded", &self.uploaded.len())
            .finish_non_exhaustive()
    }
}

impl WorldThingSprites {
    /// Uploads the indexed sprite atlas, using the same lit palette as walls.
    /// Call once after decoding, before [`Self::sync`].
    /// See the [example](Self).
    ///
    /// # Errors
    ///
    /// Reports invalid image or palette data, an oversized atlas or invalid
    /// placements. If placement validation fails, the renderer may already
    /// have received the new atlas. Retrying uploads both again.
    pub fn upload(
        &mut self,
        renderer: &mut Renderer<'_>,
        assets: &SceneAssets,
    ) -> Result<(), RenderError> {
        self.reach = self
            .images
            .iter()
            .map(SpriteImage::reach)
            .fold(0.0, |reach, image| reach.max(image));
        let mut upload = |detailed| {
            let images: Vec<_> =
                self.images.iter().map(|image| image.shown(detailed)).collect();
            renderer.set_world_sprite_images(
                &images,
                &assets.colormap,
                assets.colormap_rows,
            )
        };
        let detailed = self.images.iter().any(|it| it.detailed.is_some());
        match upload(true) {
            Err(RenderError::WorldSpriteAtlasTooLarge) if detailed => {
                warn!(
                    "high-resolution pictures of things do not fit the graphics card; using the ordinary ones"
                );
                upload(false)?;
            }
            result => result?,
        }
        self.uploaded = self
            .placements
            .iter()
            .map(|placement| {
                placement.sprite_at(0, placement.sprite.light_level, 0)
            })
            .collect();
        renderer.set_world_sprites(&self.uploaded)
    }

    /// How a frame that names this mixing table mixes with what is behind it,
    /// as any without one if the table is missing; `None` if no frame names
    /// it. See the [example](Self).
    #[must_use]
    pub fn frame_translucency(&self, table: LumpName) -> Option<Translucency> {
        self.frame_translucencies.get(&table).copied()
    }

    /// Advances spawn pictures, hides collected map pickups and draws every
    /// live actor, including those spawned during play. Reuses the uploaded
    /// atlas. Supply the current world tic and the same interpolated heights
    /// and camera used for this frame's geometry. See the [example](Self).
    ///
    /// # Errors
    ///
    /// Returns the renderer error if it rejects a sprite placement.
    pub fn sync(
        &mut self,
        level: &RuntimeLevel,
        level_tics: u32,
        frame: ThingFrame<'_>,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), RenderError> {
        let mut next = std::mem::take(&mut self.next);
        next.clear();
        let view = OverheadView::new(&frame);
        let cell_radius =
            THING_CELL_SIZE * std::f64::consts::FRAC_1_SQRT_2 + self.reach;
        for cell in &mut self.cells {
            cell.in_view = view.may_see(cell.center, cell_radius);
        }
        for placement in &self.placements {
            if self.cells.get(placement.cell).is_some_and(|cell| !cell.in_view)
                || !level.thing_spawned(placement.id)
                || level.thing_collected(placement.id)
            {
                continue;
            }
            let light_level = frame
                .light_on_bodies(level, placement.sector)
                .unwrap_or(placement.sprite.light_level);
            let (position, floor_height) =
                placement.position_and_floor_at(level, frame.plane_heights);
            let direction =
                view.direction(placement.point(), placement.angle_degrees);
            let sprite = WorldSprite {
                position,
                floor_height,
                colormap: frame.colormap(level, placement.sector),
                ..placement.sprite_at(level_tics, light_level, direction)
            };
            if self.in_view(&sprite, &frame) {
                next.push(sprite);
            }
        }
        for actor in level.actors() {
            if let Some(sprite) =
                self.actor_sprite(level, actor, level_tics, &frame, &view)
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
        level_tics: u32,
        frame: &ThingFrame<'_>,
        view: &OverheadView,
    ) -> Option<WorldSprite> {
        let state = actor.state();
        if actor.flags().no_sector {
            return None;
        }
        let (at, feet_z) = actor.interpolated_pose(frame.interpolation_alpha);
        if !view.may_see(at, self.reach) {
            return None;
        }
        let sector = level.point_sector(actor.position()).ok()?;
        let sector_light = frame.light_on_bodies(level, sector)?;
        let colormap = frame.colormap(level, sector);
        let floor_index = sector.index().checked_mul(2)?;
        let floor_height =
            frame.plane_heights.get(floor_index).copied().or_else(|| {
                level.sector(sector).map(|sector| sector.floor_height as f32)
            })?;
        let position = world_position(at.x, at.y, feet_z)?;
        let direction = view.direction(at, actor.angle_degrees());
        if let Some(thing) = actor.map_thing().filter(|_| state.is_none())
            && let Some(placement) = self.loose.get(&thing)
        {
            let sprite =
                placement.sprite_at(level_tics, sector_light, direction);
            return Some(WorldSprite {
                position,
                floor_height,
                colormap,
                ..sprite
            });
        }
        let key = match state {
            Some(state) => ActorImagesKey::Class(state.class()),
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
        let light_level = if state.is_some_and(|state| state.is_bright()) {
            FULL_BRIGHT
        } else {
            sector_light
        };
        Some(WorldSprite {
            image: *images.images.get(direction)?,
            position,
            floor_height,
            light_level,
            colormap,
            fuzz: actor.flags().shadow,
            translucency: state
                .and_then(|state| state.translucency())
                .and_then(|table| self.frame_translucency(table))
                .or(actor.flags().translucent.then_some(self.translucency)),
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
            frame.camera.position,
            frame.camera.forward,
            frame.view_tangents,
        )
    }
}

/// Whether a sphere around the sprite reaches into the view. The sphere keeps
/// the test independent of how the sprite and the camera are turned.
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
    // The near and far planes of `perspective` in the renderer's view.rs.
    if depth + radius < 1.0 || depth - radius > 32_768.0 {
        return false;
    }
    // A side plane slopes with the depth, so the radius measured across the
    // view grows by the length of the plane's normal, (tangent, 1).
    let [tangent_x, tangent_y] = view_tangents;
    horizontal <= depth * tangent_x + radius * tangent_x.hypot(1.0)
        && vertical <= depth * tangent_y + radius * tangent_y.hypot(1.0)
}

fn frame_for_tick(
    frames: &[SpriteFrame],
    fallback: SpriteFrame,
    level_tics: u32,
) -> SpriteFrame {
    let cycle_tics =
        frames.iter().map(|frame| frame.duration_tics).sum::<u32>();
    if cycle_tics == 0 {
        return fallback;
    }
    let mut tick = level_tics % cycle_tics;
    for frame in frames {
        if tick < frame.duration_tics {
            return *frame;
        }
        tick -= frame.duration_tics;
    }
    fallback
}

impl SpriteImage {
    /// Its high-resolution picture if `detailed`, or else the ordinary one.
    fn shown(&self, detailed: bool) -> WorldSpriteImage<'_> {
        let detailed = self.detailed.as_ref().filter(|_| detailed);
        let picture = detailed.unwrap_or(&self.texels);
        let [width, height] = picture.size();
        WorldSpriteImage {
            width,
            height,
            offset: self.offset,
            texels: &picture.texels,
            colors: picture.colors.as_deref(),
            drawn_size: Some(self.texels.size()),
        }
    }

    /// How far the image extends sideways from where its thing stands.
    fn reach(&self) -> f64 {
        let left = self.offset[0];
        let right = i32::from(self.texels.width) - left;
        f64::from(left.abs().max(right.abs()))
    }
}

fn world_position(x: f64, map_y: f64, height: f64) -> Option<[f32; 3]> {
    let position = [x, height, -map_y];
    let [x, y, z] = position.map(|value| value as f32);
    (x.is_finite() && y.is_finite() && z.is_finite()).then_some([x, y, z])
}

#[cfg(test)]
mod tests;
