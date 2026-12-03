mod animation;
mod owner;
mod switches;
mod walls;

pub use animation::{AnimatedRange, SceneAnimation};
pub use owner::SurfaceOwner;
pub use switches::SceneSwitch;
use switches::isolate_batches;
use walls::{QUAD_INDICES, append_line_walls};

/// Which textures animate and which are switches in a scene.
#[derive(Clone, Debug, PartialEq)]
pub struct TextureRules {
    /// Animated ranges of wall textures and flats.
    pub animations: Vec<AnimatedRange>,
    /// Switch texture pairs, in the order a press searches them.
    pub switches: Vec<[LumpName; 2]>,
}

impl TextureRules {
    /// The animated ranges and switch pairs built into classic Doom.
    #[must_use]
    pub fn classic() -> Self {
        Self {
            animations: animation::classic_ranges(),
            switches: switches::classic_pairs(),
        }
    }

    /// The rules for a map under `profile`, given the decoded `ANIMATED`
    /// and `SWITCHES` lumps of the mounted resources, if any.
    ///
    /// Where the profile reads these lumps, each one that is present
    /// replaces the corresponding built-in list completely, as in Boom,
    /// whose own lumps repeat the classic entries. Otherwise, and for a
    /// lump that is absent, the classic list applies. Switch pairs of
    /// every game version are accepted, like the classic pairs.
    #[must_use]
    pub fn for_profile(
        profile: CompatibilityProfile,
        animated: Option<&[AnimatedDefinition]>,
        switches: Option<&[SwitchDefinition]>,
    ) -> Self {
        let mut rules = Self::classic();
        if !profile.has_texture_definition_lumps() {
            return rules;
        }
        if let Some(animated) = animated {
            rules.animations = animated
                .iter()
                .map(|definition| AnimatedRange {
                    kind: if definition.wall_texture {
                        SceneMaterialKind::Wall
                    } else {
                        SceneMaterialKind::Flat
                    },
                    first: definition.first,
                    last: definition.last,
                    seconds_per_frame: f64::from(definition.tics) / 35.0,
                })
                .collect();
        }
        if let Some(switches) = switches {
            rules.switches =
                switches.iter().map(|pair| pair.textures).collect();
        }
        rules
    }
}

use crate::map::{
    bsp_cell_polygons, player_one_start, polygon_is_strictly_convex,
    subsector_polygon,
};
use crate::rules::CompatibilityProfile;
use glam::Vec3;
use redlink_resources::{
    AnimatedDefinition, DecodedMap, FlatCatalog, LumpName, MapFormat,
    MapLinedef, MapSector, MapSidedef, SwitchDefinition, WallTextureCatalog,
};
use std::collections::BTreeSet;
use thiserror::Error;

const DOOM_EYE_HEIGHT: f32 = 41.0;

/// A horizontal surface of a sector.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlaneKind {
    Floor,
    Ceiling,
}

/// One sector plane whose live height is supplied at render time.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScenePlane {
    /// Sector index in decoded map order.
    pub sector: usize,
    pub kind: PlaneKind,
}

impl ScenePlane {
    /// Index into a plane-height table holding `[floor, ceiling]` for every
    /// sector in sector order, as written by
    /// [`crate::SectorMovers::interpolated_plane_heights`].
    #[must_use]
    pub const fn height_index(self) -> usize {
        self.sector * 2
            + match self.kind {
                PlaneKind::Floor => 0,
                PlaneKind::Ceiling => 1,
            }
    }

    const fn floor(sector: usize) -> Self {
        Self { sector, kind: PlaneKind::Floor }
    }

    const fn ceiling(sector: usize) -> Self {
        Self { sector, kind: PlaneKind::Ceiling }
    }
}

/// Bound applied to a vertex height so a wall span never inverts when
/// adjacent sectors move past each other.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeightLimit {
    None,
    AtMost(ScenePlane),
    AtLeast(ScenePlane),
}

/// How a vertex height follows sector planes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VertexHeight {
    pub plane: ScenePlane,
    pub limit: HeightLimit,
}

/// Plane that pegs a wall's vertical texture coordinate.
///
/// The live coordinate is `(anchor height + offset - vertex height) /
/// texture_height`, so a texture pegged to a moving plane moves with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextureAnchor {
    pub plane: ScenePlane,
    /// Constant map-unit offset added to the anchor plane height.
    pub offset: f32,
    /// Texture height in map units.
    pub texture_height: f32,
}

/// Which classic light falloff a surface uses.
///
/// Classic Doom darkens walls running along the map X axis by one light
/// step and brightens walls along the Y axis by one, and fades planes
/// with distance by a slightly different table than walls.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SurfaceKind {
    /// A wall along neither map axis.
    Wall,
    /// A wall along the map X axis, one light step darker.
    DarkWall,
    /// A wall along the map Y axis, one light step brighter.
    BrightWall,
    /// A floor or ceiling.
    Plane,
    /// Sky backdrop, drawn by view direction at full brightness; texture
    /// coordinates and light sector are unused.
    Sky,
}

/// Sector whose live light level shades a vertex, and how it fades.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VertexLight {
    /// Sector index in decoded map order.
    pub sector: usize,
    pub surface: SurfaceKind,
}

/// Edge of a masked middle texture: a texture drawn once, without tiling,
/// in the opening of a two-sided line, between the higher floor and the
/// lower ceiling of its two sectors.
///
/// The texture's top is `top_offset` above the lower ceiling, or above the
/// higher floor when `on_floor` is set (classic lower-unpegged lines). The
/// edge is the texture's top, or its bottom one texture height below,
/// clamped into the opening, so a closed opening collapses the texture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MaskedEdge {
    /// Sector indices of the line's two sides, in decoded map order.
    pub sectors: [usize; 2],
    /// Whether the texture is placed from the higher floor.
    pub on_floor: bool,
    /// Map units from the placing plane up to the texture's top.
    pub top_offset: f32,
    /// Texture height in map units.
    pub texture_height: f32,
    /// Whether this is the texture's bottom edge.
    pub bottom: bool,
}

impl MaskedEdge {
    /// Live height of the edge and of the texture's unclamped top, from a
    /// plane-height table.
    fn resolve(&self, heights: &[f32]) -> Option<(f32, f32)> {
        self.resolve_with(|sector, kind| {
            heights.get(ScenePlane { sector, kind }.height_index()).copied()
        })
    }

    /// Height of the edge and of the texture's unclamped top, from a
    /// lookup of plane heights.
    fn resolve_with(
        &self,
        plane: impl Fn(usize, PlaneKind) -> Option<f32>,
    ) -> Option<(f32, f32)> {
        let [first, second] = self.sectors;
        let low = plane(first, PlaneKind::Floor)?
            .max(plane(second, PlaneKind::Floor)?);
        let high = plane(first, PlaneKind::Ceiling)?
            .min(plane(second, PlaneKind::Ceiling)?)
            .max(low);
        let top = if self.on_floor { low } else { high } + self.top_offset;
        let edge = if self.bottom { top - self.texture_height } else { top };
        Some((edge.clamp(low, high), top))
    }
}

/// One CPU-side vertex ready for renderer upload.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneVertex {
    /// Right-handed world position: map X, height, negative map Y. The
    /// height is resolved from the map's initial sector heights.
    pub position: Vec3,
    /// Repeating normalized texture coordinates at the initial heights.
    pub uv: [f32; 2],
    /// Sector planes the live vertex height follows.
    pub height: VertexHeight,
    /// Plane pegging the live vertical texture coordinate; `None` keeps
    /// `uv[1]` unchanged, as for world-aligned flats.
    pub texture_anchor: Option<TextureAnchor>,
    /// Edge of a masked middle texture. When set, it decides the live
    /// height and vertical texture coordinate; `height` and
    /// `texture_anchor` are unused.
    pub masked: Option<MaskedEdge>,
    /// Sector light and falloff shading this vertex.
    pub light: VertexLight,
    /// Map element the surface belongs to, for visible-surface reporting.
    pub owner: SurfaceOwner,
}

impl SceneVertex {
    /// Resolves the live height and vertical texture coordinate from a
    /// plane-height table. This is the reference for the renderer's shader.
    #[must_use]
    pub fn resolve(&self, heights: &[f32]) -> Option<(f32, f32)> {
        if let Some(edge) = self.masked {
            let (y, top) = edge.resolve(heights)?;
            return Some((y, (top - y) / edge.texture_height));
        }
        let height = |plane: ScenePlane| heights.get(plane.height_index());
        let mut y = *height(self.height.plane)?;
        match self.height.limit {
            HeightLimit::None => {}
            HeightLimit::AtMost(plane) => y = y.min(*height(plane)?),
            HeightLimit::AtLeast(plane) => y = y.max(*height(plane)?),
        }
        let v = match self.texture_anchor {
            None => self.uv[1],
            Some(anchor) => {
                (height(anchor.plane)? + anchor.offset - y)
                    / anchor.texture_height
            }
        };
        Some((y, v))
    }
}

/// One wall material referenced by scene batches.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SceneMaterial {
    /// Resolved classic texture name.
    pub name: LumpName,
    /// Resource namespace and mapping policy for this material.
    pub kind: SceneMaterialKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SceneMaterialKind {
    Wall,
    Flat,
}

/// Contiguous index range drawn with one material.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SceneBatch {
    /// Index into [`MapScene::materials`].
    pub material: usize,
    /// First index in [`MapScene::indices`].
    pub first_index: u32,
    /// Number of indices in this batch.
    pub index_count: u32,
}

/// Initial camera derived from the player-one map start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Provisional eye position in world space.
    pub position: Vec3,
    /// Unit direction in the horizontal plane.
    pub forward: Vec3,
}

/// Semantic movement and look input for one update.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CameraInput {
    /// Forward/backward axis in `-1..=1`.
    pub forward: f32,
    /// Right/left strafe axis in `-1..=1`.
    pub strafe: f32,
    /// Up/down noclip axis in `-1..=1`.
    pub vertical: f32,
    /// Horizontal look delta in radians.
    pub yaw: f32,
    /// Vertical look delta in radians.
    pub pitch: f32,
}

/// Temporary free-flight controller used before Doom player physics exists.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoclipController {
    camera: Camera,
    yaw: f32,
    pitch: f32,
    speed: f32,
}

impl NoclipController {
    /// Creates a controller from the map's initial view.
    #[must_use]
    pub fn new(camera: Camera, speed: f32) -> Self {
        let yaw = (-camera.forward.z).atan2(camera.forward.x);
        let pitch = camera.forward.y.asin();
        Self { camera, yaw, pitch, speed }
    }

    /// Advances the camera using elapsed real time and semantic input.
    pub fn update(&mut self, input: CameraInput, elapsed_seconds: f32) {
        self.yaw += input.yaw;
        self.pitch = (self.pitch + input.pitch)
            .clamp(-89.0_f32.to_radians(), 89.0_f32.to_radians());
        let horizontal = self.pitch.cos();
        self.camera.forward = Vec3::new(
            self.yaw.cos() * horizontal,
            self.pitch.sin(),
            -self.yaw.sin() * horizontal,
        );
        let flat_forward = Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin());
        let right = Vec3::new(-flat_forward.z, 0.0, flat_forward.x);
        let movement = flat_forward * input.forward
            + right * input.strafe
            + Vec3::Y * input.vertical;
        self.camera.position += movement.normalize_or_zero()
            * self.speed
            * elapsed_seconds.max(0.0);
    }

    /// Current renderer-facing camera.
    #[must_use]
    pub const fn camera(self) -> Camera {
        self.camera
    }
}

/// Static textured-wall proof-of-concept scene derived from a validated map.
#[derive(Clone, Debug, PartialEq)]
pub struct MapScene {
    /// Wall vertices.
    pub vertices: Vec<SceneVertex>,
    /// Triangle indices into [`Self::vertices`].
    pub indices: Vec<u32>,
    /// Wall materials used by this scene.
    pub materials: Vec<SceneMaterial>,
    /// Contiguous material draw ranges.
    pub batches: Vec<SceneBatch>,
    /// Classic animated ranges among [`Self::materials`].
    pub animations: Vec<SceneAnimation>,
    /// Surfaces whose texture a switch press exchanges.
    pub switches: Vec<SceneSwitch>,
    /// Initial player view.
    pub camera: Camera,
    /// Geometry-conversion counts useful for validating map coverage.
    pub diagnostics: SceneDiagnostics,
}

impl MapScene {
    /// Writes the material each batch shows `level_seconds` into the level,
    /// by batch index. Animated textures and flats advance, a switch
    /// surface whose line `switch_toggled` reports shows its other
    /// texture, and every other batch keeps its own material.
    pub fn batch_materials(
        &self,
        level_seconds: f64,
        switch_toggled: impl Fn(usize) -> bool,
        out: &mut Vec<usize>,
    ) {
        let mut shown: Vec<usize> = (0..self.materials.len()).collect();
        for animation in &self.animations {
            animation.apply(level_seconds, &mut shown);
        }
        out.clear();
        out.extend(self.batches.iter().map(|batch| batch.material));
        for switch in &self.switches {
            if let Some(material) = out.get_mut(switch.batch)
                && switch_toggled(switch.line)
            {
                *material = switch.toggled_material;
            }
        }
        for material in out.iter_mut() {
            *material = shown.get(*material).copied().unwrap_or(*material);
        }
    }
}

/// Integrity report for plane reconstruction, not a rendering-correctness score.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SceneDiagnostics {
    pub subsectors_total: usize,
    pub closed_seg_chains: usize,
    pub bounded_bsp_cells: usize,
    pub rejected_bsp_cells: usize,
    pub valid_plane_polygons: usize,
    pub invalid_plane_polygons: usize,
    /// Subsectors whose segs reference more than one sector; their planes
    /// use the first seg's sector.
    pub mixed_sector_subsectors: usize,
    pub rejected_bsp_cell_indices: Vec<usize>,
    pub invalid_plane_polygon_indices: Vec<usize>,
    pub mixed_sector_subsector_indices: Vec<usize>,
}

/// Failure while converting decoded map data into a render scene.
#[derive(Debug, Error, PartialEq)]
pub enum SceneError {
    /// This proof-of-concept builder currently supports classic Doom maps.
    #[error("map format {0:?} is not supported by the scene builder")]
    UnsupportedMapFormat(MapFormat),
    /// The map has no player-one start thing.
    #[error("map has no player-one start")]
    MissingPlayerStart,
    /// A coordinate cannot be represented by the renderer's f32 world space.
    #[error(
        "map contains a non-finite or out-of-range {field} coordinate: {value}"
    )]
    InvalidCoordinate {
        /// Coordinate role.
        field: &'static str,
        /// Original map value.
        value: f64,
    },
    /// The generated mesh exceeds the renderer's u32 index range.
    #[error("map wall mesh has too many vertices")]
    TooManyVertices,
    /// A declared wall material is absent from the mounted texture catalog.
    #[error("wall texture {0} is not defined by the mounted resources")]
    MissingWallTexture(LumpName),
    /// A declared flat material is absent from the mounted flat namespace.
    #[error("flat {0} is not defined by the mounted resources")]
    MissingFlat(LumpName),
    /// No seg of a BSP leaf resolves to a sector.
    #[error("subsector {0} does not reference a usable sector")]
    InvalidSubsector(usize),
}

/// Flat that marks a plane as open sky.
const SKY_FLAT: &str = "F_SKY1";

/// The sky flat and the wall texture drawn in its place.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Sky<'a> {
    flat: LumpName,
    texture: LumpName,
    /// For every sector with a sky ceiling, the sector with the highest
    /// ceiling among the sky sectors it is connected to; see
    /// [`sky_group_tops`].
    tops: &'a [Option<usize>],
}

impl<'a> Sky<'a> {
    /// Resolves the sky for a map, or `None` when its texture is absent;
    /// sky planes are then omitted.
    fn for_map(
        map_name: &str,
        textures: &WallTextureCatalog,
        tops: &'a [Option<usize>],
    ) -> Option<Self> {
        let texture = classic_sky_texture(map_name)?;
        textures.get(texture)?;
        Some(Self { flat: LumpName::parse(SKY_FLAT).ok()?, texture, tops })
    }

    /// Highest sky sector connected to `sector`, when it has a sky ceiling.
    fn top(&self, sector: usize) -> Option<usize> {
        self.tops.get(sector).copied().flatten()
    }
}

/// For every sector with a sky ceiling, finds the sector with the highest
/// ceiling among the sky sectors reachable from it across two-sided lines.
///
/// Classic Doom leaves the gap above a line between two sky ceilings to the
/// sky, so a lower sky ceiling never hides what is seen through such a
/// line. Drawing every sky ceiling of a connected group at the group's
/// highest ceiling reproduces that with depth-tested geometry. `links` are
/// the sector pairs of two-sided lines.
fn sky_group_tops(
    sectors: &[MapSector],
    links: impl Iterator<Item = (usize, usize)>,
) -> Vec<Option<usize>> {
    let sky_flat = LumpName::parse(SKY_FLAT).ok();
    let is_sky = |index: usize| {
        sectors.get(index).is_some_and(|sector| {
            sky_flat.is_some() && sector.ceiling_flat == sky_flat
        })
    };
    // Union-find over sectors; a root is the highest sector of its group.
    let mut parent: Vec<usize> = (0..sectors.len()).collect();
    let find = |parent: &mut Vec<usize>, mut index: usize| {
        while let Some(&next) = parent.get(index)
            && next != index
        {
            // Halve the path so later lookups are short.
            let grandparent = parent.get(next).copied().unwrap_or(next);
            if let Some(slot) = parent.get_mut(index) {
                *slot = grandparent;
            }
            index = grandparent;
        }
        index
    };
    let height = |index: usize| {
        sectors.get(index).map_or(i32::MIN, |sector| sector.ceiling_height)
    };
    for (first, second) in links {
        if !is_sky(first) || !is_sky(second) {
            continue;
        }
        let (first, second) =
            (find(&mut parent, first), find(&mut parent, second));
        if first == second {
            continue;
        }
        // Ties keep the lower index as the root, for a stable result.
        let (root, child) = if (height(second), std::cmp::Reverse(second))
            > (height(first), std::cmp::Reverse(first))
        {
            (second, first)
        } else {
            (first, second)
        };
        if let Some(slot) = parent.get_mut(child) {
            *slot = root;
        }
    }
    (0..sectors.len())
        .map(|index| is_sky(index).then(|| find(&mut parent, index)))
        .collect()
}

/// Sky texture classic Doom selects from the map name: `SKY1`–`SKY4` by
/// episode for `ExMy`, and `SKY1`, `SKY2` or `SKY3` for `MAPxx` below 12,
/// below 21, and from 21. Other names use `SKY1`.
fn classic_sky_texture(map_name: &str) -> Option<LumpName> {
    let name = match map_name.as_bytes() {
        [b'E', b'2', b'M', ..] => "SKY2",
        [b'E', b'3', b'M', ..] => "SKY3",
        [b'E', b'4', b'M', ..] => "SKY4",
        [b'M', b'A', b'P', tens @ b'0'..=b'9', ones @ b'0'..=b'9', ..] => {
            match (tens - b'0') * 10 + (ones - b'0') {
                0..12 => "SKY1",
                12..21 => "SKY2",
                _ => "SKY3",
            }
        }
        _ => "SKY1",
    };
    LumpName::parse(name).ok()
}

/// Builds textured vertical wall spans and a provisional starting camera.
///
/// `moving` lists sectors whose planes can move (see
/// [`crate::movable_sectors`]); spans bounded by them are kept even when
/// they have no height at load time. `rules` names the textures that
/// animate and the switch pairs.
///
/// One-sided lines produce a floor-to-ceiling wall. Two-sided lines produce
/// lower and upper spans only where adjacent sector heights differ, preserving
/// the opening between them. Classic texture offsets and upper/lower pegging
/// flags determine repeating UV coordinates. A middle texture on a two-sided
/// line is drawn once in the opening. Planes whose flat is `F_SKY1`, and
/// upper spans between two such ceilings, become sky surfaces.
pub fn build_map_scene(
    map: &DecodedMap,
    textures: &WallTextureCatalog,
    flats: &FlatCatalog,
    moving: &BTreeSet<usize>,
    rules: &TextureRules,
) -> Result<MapScene, SceneError> {
    if map.format() != MapFormat::Doom {
        return Err(SceneError::UnsupportedMapFormat(map.format()));
    }
    let vertices: Vec<_> = map.vertices().collect();
    let sidedefs: Vec<_> = map.sidedefs().collect();
    let sectors: Vec<_> = map.sectors().collect();
    let mut scene_vertices = Vec::new();
    let mut indices = Vec::new();
    let mut materials = Vec::new();
    let mut batches = Vec::new();
    let sky_tops = sky_group_tops(
        &sectors,
        map.linedefs().filter_map(|line| {
            let sector =
                |side: Option<usize>| Some(sidedefs.get(side?)?.sector);
            Some((sector(line.front)?, sector(line.back)?))
        }),
    );
    let sky = Sky::for_map(map.name(), textures, &sky_tops);

    let mut pending_switches = Vec::new();
    for (line_index, line) in map.linedefs().enumerate() {
        let Some(start) = vertices.get(line.start).copied() else {
            continue;
        };
        let Some(end) = vertices.get(line.end).copied() else {
            continue;
        };
        let switch = append_line_walls(
            (line_index, line),
            start,
            end,
            &sidedefs,
            &sectors,
            moving,
            sky,
            &rules.switches,
            &mut scene_vertices,
            &mut indices,
            &mut materials,
            &mut batches,
            textures,
        )?;
        pending_switches.extend(switch.map(|switch| (line_index, switch)));
    }

    let diagnostics = append_planes(
        map,
        &vertices,
        &sidedefs,
        &sectors,
        flats,
        sky,
        &mut scene_vertices,
        &mut indices,
        &mut materials,
        &mut batches,
    )?;

    let animations = animation::add_animations(
        &mut materials,
        textures,
        flats,
        &rules.animations,
    );
    let ranges: Vec<_> = pending_switches
        .iter()
        .map(|(_, switch)| (switch.first_index, QUAD_INDICES))
        .collect();
    let switches = isolate_batches(&mut batches, &ranges)
        .into_iter()
        .zip(&pending_switches)
        .filter_map(|(batch, (line, switch))| {
            Some(SceneSwitch {
                line: *line,
                batch: batch?,
                toggled_material: switch.toggled_material,
            })
        })
        .collect();

    let start = player_one_start(map).ok_or(SceneError::MissingPlayerStart)?;
    let x = finite_f32("player X", start.x)?;
    let y = finite_f32("player Y", start.y)?;
    let height = finite_f32("player height", start.height)?;
    let angle = f32::from(start.angle).to_radians();
    let camera = Camera {
        position: Vec3::new(x, height + DOOM_EYE_HEIGHT, -y),
        forward: Vec3::new(angle.cos(), 0.0, -angle.sin()),
    };

    Ok(MapScene {
        vertices: scene_vertices,
        indices,
        materials,
        batches,
        animations,
        switches,
        camera,
        diagnostics,
    })
}

const fn unlimited(plane: ScenePlane) -> VertexHeight {
    VertexHeight { plane, limit: HeightLimit::None }
}

#[allow(
    clippy::too_many_arguments,
    reason = "scene buffers form one explicit conversion boundary"
)]
fn append_planes(
    map: &DecodedMap,
    vertices: &[redlink_resources::MapVertex],
    sidedefs: &[MapSidedef],
    sectors: &[MapSector],
    flats: &FlatCatalog,
    sky: Option<Sky<'_>>,
    scene_vertices: &mut Vec<SceneVertex>,
    indices: &mut Vec<u32>,
    materials: &mut Vec<SceneMaterial>,
    batches: &mut Vec<SceneBatch>,
) -> Result<SceneDiagnostics, SceneError> {
    let segs: Vec<_> = map.segs().collect();
    let lines: Vec<_> = map.linedefs().collect();
    let mut bsp_polygons = bsp_cell_polygons(map, vertices).into_iter();
    let mut diagnostics = SceneDiagnostics {
        subsectors_total: map.subsectors().len(),
        ..SceneDiagnostics::default()
    };
    for (subsector_index, subsector) in map.subsectors().enumerate() {
        let bsp_polygon = bsp_polygons.next().flatten();
        let Some(end) = subsector.first_seg.checked_add(subsector.seg_count)
        else {
            return Err(SceneError::InvalidSubsector(subsector_index));
        };
        let Some(run) = segs.get(subsector.first_seg..end) else {
            return Err(SceneError::InvalidSubsector(subsector_index));
        };
        if subsector_polygon(run, vertices).is_some() {
            diagnostics.closed_seg_chains += 1;
        }
        let Some(polygon) = bsp_polygon else {
            diagnostics.rejected_bsp_cells += 1;
            diagnostics.rejected_bsp_cell_indices.push(subsector_index);
            continue;
        };
        diagnostics.bounded_bsp_cells += 1;
        if !polygon_is_strictly_convex(&polygon) {
            diagnostics.invalid_plane_polygons += 1;
            diagnostics.invalid_plane_polygon_indices.push(subsector_index);
            continue;
        }
        diagnostics.valid_plane_polygons += 1;
        let (sector_index, mixed) = subsector_sector(run, &lines, sidedefs)
            .ok_or(SceneError::InvalidSubsector(subsector_index))?;
        if mixed {
            diagnostics.mixed_sector_subsectors += 1;
            diagnostics.mixed_sector_subsector_indices.push(subsector_index);
        }
        let sector = sectors
            .get(sector_index)
            .ok_or(SceneError::InvalidSubsector(subsector_index))?;
        for (plane, height, flat) in [
            (
                ScenePlane::floor(sector_index),
                sector.floor_height,
                sector.floor_flat,
            ),
            (
                ScenePlane::ceiling(sector_index),
                sector.ceiling_height,
                sector.ceiling_flat,
            ),
        ] {
            let Some(flat) = flat else { continue };
            let Some((material, surface)) =
                plane_surface(flat, plane.kind, sky, flats)?
            else {
                continue;
            };
            // A sky ceiling is drawn at its group's highest ceiling.
            let group_top = sky
                .filter(|_| {
                    surface == SurfaceKind::Sky
                        && plane.kind == PlaneKind::Ceiling
                })
                .and_then(|sky| sky.top(sector_index))
                .and_then(|top| Some((top, sectors.get(top)?.ceiling_height)));
            let (plane, height) = match group_top {
                Some((top, height)) => (ScenePlane::ceiling(top), height),
                None => (plane, height),
            };
            append_plane(
                &polygon,
                subsector_index,
                height,
                plane,
                material,
                surface,
                scene_vertices,
                indices,
                materials,
                batches,
            )?;
        }
    }
    Ok(diagnostics)
}

/// Material and surface kind of a plane drawn with `flat`, or `None` when
/// the plane is not drawn: an open-sky ceiling without a sky texture.
fn plane_surface(
    flat: LumpName,
    kind: PlaneKind,
    sky: Option<Sky<'_>>,
    flats: &FlatCatalog,
) -> Result<Option<(SceneMaterial, SurfaceKind)>, SceneError> {
    if let Some(sky) = sky.filter(|sky| sky.flat == flat) {
        let material =
            SceneMaterial { name: sky.texture, kind: SceneMaterialKind::Wall };
        return Ok(Some((material, SurfaceKind::Sky)));
    }
    if kind == PlaneKind::Ceiling && flat.as_str() == SKY_FLAT {
        return Ok(None);
    }
    flats.get(flat).ok_or(SceneError::MissingFlat(flat))?;
    let material = SceneMaterial { name: flat, kind: SceneMaterialKind::Flat };
    Ok(Some((material, SurfaceKind::Plane)))
}

/// Resolves the sector a subsector's planes belong to, and whether its segs
/// disagree about it.
///
/// The first seg with a resolvable side decides, as in classic Doom and in
/// [`crate::RuntimeLevel`], so rendering and collision agree. Node builders
/// emit disagreeing segs for unclosed or self-referencing sectors; those
/// maps load and play in the original engine.
fn subsector_sector(
    run: &[redlink_resources::MapSeg],
    lines: &[MapLinedef],
    sidedefs: &[MapSidedef],
) -> Option<(usize, bool)> {
    let mut sectors = run.iter().filter_map(|seg| {
        let line = lines.get(seg.linedef?)?;
        let side = match seg.direction {
            0 => line.front,
            1 => line.back,
            _ => None,
        }?;
        Some(sidedefs.get(side)?.sector)
    });
    let first = sectors.next()?;
    Some((first, sectors.any(|sector| sector != first)))
}

#[allow(
    clippy::too_many_arguments,
    reason = "one plane appends to all scene buffers"
)]
fn append_plane(
    polygon: &[redlink_resources::MapVertex],
    subsector: usize,
    height: i32,
    plane: ScenePlane,
    key: SceneMaterial,
    surface: SurfaceKind,
    vertices: &mut Vec<SceneVertex>,
    indices: &mut Vec<u32>,
    materials: &mut Vec<SceneMaterial>,
    batches: &mut Vec<SceneBatch>,
) -> Result<(), SceneError> {
    let base = u32::try_from(vertices.len())
        .map_err(|_| SceneError::TooManyVertices)?;
    for point in polygon {
        let x = finite_f32("subsector X", point.x)?;
        let map_y = finite_f32("subsector Y", point.y)?;
        vertices.push(SceneVertex {
            position: Vec3::new(x, height as f32, -map_y),
            uv: [x / 64.0, -map_y / 64.0],
            height: unlimited(plane),
            texture_anchor: None,
            masked: None,
            light: VertexLight { sector: plane.sector, surface },
            owner: SurfaceOwner::Subsector(subsector),
        });
    }
    let before = indices.len();
    for index in 1..polygon.len().saturating_sub(1) {
        let middle = base
            + u32::try_from(index).map_err(|_| SceneError::TooManyVertices)?;
        let last = middle + 1;
        if plane.kind == PlaneKind::Ceiling {
            indices.extend([base, last, middle]);
        } else {
            indices.extend([base, middle, last]);
        }
    }
    let count = u32::try_from(indices.len() - before)
        .map_err(|_| SceneError::TooManyVertices)?;
    let material =
        materials.iter().position(|item| *item == key).unwrap_or_else(|| {
            materials.push(key);
            materials.len() - 1
        });
    if let Some(last) =
        batches.last_mut().filter(|batch| batch.material == material)
    {
        last.index_count = last
            .index_count
            .checked_add(count)
            .ok_or(SceneError::TooManyVertices)?;
    } else {
        batches.push(SceneBatch {
            material,
            first_index: u32::try_from(before)
                .map_err(|_| SceneError::TooManyVertices)?,
            index_count: count,
        });
    }
    Ok(())
}

fn finite_f32(field: &'static str, value: f64) -> Result<f32, SceneError> {
    let converted = value as f32;
    if converted.is_finite() {
        Ok(converted)
    } else {
        Err(SceneError::InvalidCoordinate { field, value })
    }
}

#[cfg(test)]
mod tests;
