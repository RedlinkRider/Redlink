use glam::Vec3;
use redlink_resources::{
    DecodedMap, FlatCatalog, LumpName, MapFormat, MapLinedef, MapNode,
    MapNodeChild, MapSector, MapSidedef, WallTextureCatalog,
};
use thiserror::Error;

const PLAYER_ONE_START: u16 = 1;
const DOOM_EYE_HEIGHT: f32 = 41.0;

/// One CPU-side vertex ready for renderer upload.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneVertex {
    /// Right-handed world position: map X, height, negative map Y.
    pub position: Vec3,
    /// Repeating normalized wall-texture coordinates.
    pub uv: [f32; 2],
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
    /// Initial player view.
    pub camera: Camera,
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
    /// BSP leaf geometry cannot safely be triangulated.
    #[error("subsector {0} is not a closed convex polygon")]
    InvalidSubsector(usize),
}

/// Builds textured vertical wall spans and a provisional starting camera.
///
/// One-sided lines produce a floor-to-ceiling wall. Two-sided lines produce
/// lower and upper spans only where adjacent sector heights differ, preserving
/// the opening between them. Classic texture offsets and upper/lower pegging
/// flags determine repeating UV coordinates. Two-sided middle textures,
/// floors and ceilings remain later scene-building phases.
pub fn build_map_scene(
    map: &DecodedMap,
    textures: &WallTextureCatalog,
    flats: &FlatCatalog,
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

    for line in map.linedefs() {
        let Some(start) = vertices.get(line.start).copied() else {
            continue;
        };
        let Some(end) = vertices.get(line.end).copied() else {
            continue;
        };
        append_line_walls(
            line,
            start,
            end,
            &sidedefs,
            &sectors,
            &mut scene_vertices,
            &mut indices,
            &mut materials,
            &mut batches,
            textures,
        )?;
    }

    append_planes(
        map,
        &vertices,
        &sidedefs,
        &sectors,
        flats,
        &mut scene_vertices,
        &mut indices,
        &mut materials,
        &mut batches,
    )?;

    let start = map
        .things()
        .find(|thing| thing.type_id == PLAYER_ONE_START)
        .ok_or(SceneError::MissingPlayerStart)?;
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
        camera,
    })
}

#[allow(
    clippy::too_many_arguments,
    reason = "map graph inputs and scene outputs are kept explicit at this conversion boundary"
)]
fn append_line_walls(
    line: MapLinedef,
    start: redlink_resources::MapVertex,
    end: redlink_resources::MapVertex,
    sidedefs: &[MapSidedef],
    sectors: &[MapSector],
    vertices: &mut Vec<SceneVertex>,
    indices: &mut Vec<u32>,
    materials: &mut Vec<SceneMaterial>,
    batches: &mut Vec<SceneBatch>,
    textures: &WallTextureCatalog,
) -> Result<(), SceneError> {
    let mut builder =
        WallBuilder { vertices, indices, materials, batches, textures };
    let front = line.front.and_then(|index| sidedefs.get(index));
    let back = line.back.and_then(|index| sidedefs.get(index));
    let front_sector = front.and_then(|side| sectors.get(side.sector));
    let back_sector = back.and_then(|side| sectors.get(side.sector));

    match (front, front_sector, back, back_sector) {
        (Some(front), Some(front_sector), Some(back), Some(back_sector)) => {
            builder.append_side(
                start,
                end,
                front,
                front_sector,
                back_sector,
                line.flags,
                false,
            )?;
            builder.append_side(
                end,
                start,
                back,
                back_sector,
                front_sector,
                line.flags,
                true,
            )?;
        }
        (Some(side), Some(sector), _, _) => {
            builder
                .append_middle(start, end, side, sector, line.flags, false)?;
        }
        (_, _, Some(side), Some(sector)) => {
            builder
                .append_middle(end, start, side, sector, line.flags, true)?;
        }
        _ => {}
    }
    Ok(())
}

struct WallBuilder<'a> {
    vertices: &'a mut Vec<SceneVertex>,
    indices: &'a mut Vec<u32>,
    materials: &'a mut Vec<SceneMaterial>,
    batches: &'a mut Vec<SceneBatch>,
    textures: &'a WallTextureCatalog,
}

impl WallBuilder<'_> {
    fn append_middle(
        &mut self,
        start: redlink_resources::MapVertex,
        end: redlink_resources::MapVertex,
        side: &MapSidedef,
        sector: &MapSector,
        flags: u32,
        reverse_u: bool,
    ) -> Result<(), SceneError> {
        let Some(material) = side.middle else { return Ok(()) };
        let texture = self.texture(material)?;
        let anchor = if flags & 0x10 != 0 {
            sector.floor_height + i32::from(texture.height)
        } else {
            sector.ceiling_height
        } + side.y_offset;
        self.append_span(
            start,
            end,
            sector.floor_height,
            sector.ceiling_height,
            anchor,
            side,
            material,
            reverse_u,
        )
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "wall ownership, geometry and adjacent heights jointly determine one side"
    )]
    fn append_side(
        &mut self,
        start: redlink_resources::MapVertex,
        end: redlink_resources::MapVertex,
        side: &MapSidedef,
        sector: &MapSector,
        opposite: &MapSector,
        flags: u32,
        reverse_u: bool,
    ) -> Result<(), SceneError> {
        if sector.floor_height < opposite.floor_height
            && let Some(material) = side.lower
        {
            self.texture(material)?;
            let anchor = if flags & 0x10 != 0 {
                sector.ceiling_height
            } else {
                opposite.floor_height
            } + side.y_offset;
            self.append_span(
                start,
                end,
                sector.floor_height,
                opposite.floor_height,
                anchor,
                side,
                material,
                reverse_u,
            )?;
        }
        if sector.ceiling_height > opposite.ceiling_height
            && let Some(material) = side.upper
        {
            let texture = self.texture(material)?;
            let anchor = if flags & 0x08 != 0 {
                sector.ceiling_height
            } else {
                opposite.ceiling_height + i32::from(texture.height)
            } + side.y_offset;
            self.append_span(
                start,
                end,
                opposite.ceiling_height,
                sector.ceiling_height,
                anchor,
                side,
                material,
                reverse_u,
            )?;
        }
        Ok(())
    }

    fn texture(
        &self,
        name: LumpName,
    ) -> Result<&redlink_resources::IndexedImage, SceneError> {
        self.textures.get(name).ok_or(SceneError::MissingWallTexture(name))
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "a wall quad requires endpoints, vertical bounds and material mapping inputs"
    )]
    fn append_span(
        &mut self,
        start: redlink_resources::MapVertex,
        end: redlink_resources::MapVertex,
        bottom: i32,
        top: i32,
        anchor: i32,
        side: &MapSidedef,
        material_name: LumpName,
        reverse_u: bool,
    ) -> Result<(), SceneError> {
        if bottom >= top || (start.x == end.x && start.y == end.y) {
            return Ok(());
        }
        let texture = self.texture(material_name)?;
        let texture_width = f32::from(texture.width);
        let texture_height = f32::from(texture.height);
        let base = u32::try_from(self.vertices.len())
            .map_err(|_| SceneError::TooManyVertices)?;
        let x1 = finite_f32("vertex X", start.x)?;
        let z1 = -finite_f32("vertex Y", start.y)?;
        let x2 = finite_f32("vertex X", end.x)?;
        let z2 = -finite_f32("vertex Y", end.y)?;
        let length = ((x2 - x1).powi(2) + (z2 - z1).powi(2)).sqrt();
        let bottom_f32 = bottom as f32;
        let top_f32 = top as f32;
        let source_u0 = side.x_offset as f32 / texture_width;
        let source_u1 = (side.x_offset as f32 + length) / texture_width;
        let (u0, u1) = if reverse_u {
            (source_u1, source_u0)
        } else {
            (source_u0, source_u1)
        };
        let v_bottom = (anchor as f32 - bottom_f32) / texture_height;
        let v_top = (anchor as f32 - top_f32) / texture_height;
        self.vertices.extend([
            SceneVertex {
                position: Vec3::new(x1, bottom_f32, z1),
                uv: [u0, v_bottom],
            },
            SceneVertex {
                position: Vec3::new(x2, bottom_f32, z2),
                uv: [u1, v_bottom],
            },
            SceneVertex {
                position: Vec3::new(x2, top_f32, z2),
                uv: [u1, v_top],
            },
            SceneVertex {
                position: Vec3::new(x1, top_f32, z1),
                uv: [u0, v_top],
            },
        ]);
        self.indices.extend([
            base,
            base + 1,
            base + 2,
            base,
            base + 2,
            base + 3,
        ]);
        let material = self.material_index(material_name);
        self.push_batch(material, 6)?;
        Ok(())
    }

    fn material_index(&mut self, name: LumpName) -> usize {
        let key = SceneMaterial { name, kind: SceneMaterialKind::Wall };
        self.materials
            .iter()
            .position(|material| *material == key)
            .unwrap_or_else(|| {
                self.materials.push(key);
                self.materials.len() - 1
            })
    }

    fn push_batch(
        &mut self,
        material: usize,
        count: u32,
    ) -> Result<(), SceneError> {
        if let Some(last) = self.batches.last_mut()
            && last.material == material
        {
            last.index_count = last
                .index_count
                .checked_add(count)
                .ok_or(SceneError::TooManyVertices)?;
            return Ok(());
        }
        let first_index = u32::try_from(self.indices.len())
            .map_err(|_| SceneError::TooManyVertices)?
            - count;
        self.batches.push(SceneBatch {
            material,
            first_index,
            index_count: count,
        });
        Ok(())
    }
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
    scene_vertices: &mut Vec<SceneVertex>,
    indices: &mut Vec<u32>,
    materials: &mut Vec<SceneMaterial>,
    batches: &mut Vec<SceneBatch>,
) -> Result<(), SceneError> {
    let segs: Vec<_> = map.segs().collect();
    let lines: Vec<_> = map.linedefs().collect();
    let leaf_polygons = bsp_leaf_polygons(map, vertices)?;
    let sky = LumpName::parse("F_SKY1").ok();
    for (subsector_index, subsector) in map.subsectors().enumerate() {
        let Some(end) = subsector.first_seg.checked_add(subsector.seg_count)
        else {
            return Err(SceneError::InvalidSubsector(subsector_index));
        };
        let Some(run) = segs.get(subsector.first_seg..end) else {
            return Err(SceneError::InvalidSubsector(subsector_index));
        };
        let polygon = leaf_polygons
            .get(subsector_index)
            .and_then(Option::as_ref)
            .cloned()
            .or_else(|| convex_subsector(run, vertices));
        let Some(polygon) = polygon else {
            continue;
        };
        let mut sector_index = None;
        for seg in run {
            let line = seg
                .linedef
                .and_then(|index| lines.get(index))
                .ok_or(SceneError::InvalidSubsector(subsector_index))?;
            let side_index = match seg.direction {
                0 => line.front,
                1 => line.back,
                _ => None,
            }
            .ok_or(SceneError::InvalidSubsector(subsector_index))?;
            let side = sidedefs
                .get(side_index)
                .ok_or(SceneError::InvalidSubsector(subsector_index))?;
            if sector_index
                .replace(side.sector)
                .is_some_and(|sector| sector != side.sector)
            {
                return Err(SceneError::InvalidSubsector(subsector_index));
            }
        }
        let sector = sector_index
            .and_then(|index| sectors.get(index))
            .ok_or(SceneError::InvalidSubsector(subsector_index))?;
        if let Some(name) = sector.floor_flat {
            append_plane(
                &polygon,
                sector.floor_height,
                name,
                false,
                flats,
                scene_vertices,
                indices,
                materials,
                batches,
            )?;
        }
        if let Some(name) =
            sector.ceiling_flat.filter(|name| Some(*name) != sky)
        {
            append_plane(
                &polygon,
                sector.ceiling_height,
                name,
                true,
                flats,
                scene_vertices,
                indices,
                materials,
                batches,
            )?;
        }
    }
    Ok(())
}

fn bsp_leaf_polygons(
    map: &DecodedMap,
    vertices: &[redlink_resources::MapVertex],
) -> Result<Vec<Option<Vec<redlink_resources::MapVertex>>>, SceneError> {
    let nodes: Vec<_> = map.nodes().collect();
    let mut leaves = vec![None; map.subsectors().len()];
    let Some(root_index) = nodes.len().checked_sub(1) else {
        return Ok(leaves);
    };
    let bounds = map_bounds(vertices).ok_or(SceneError::InvalidSubsector(0))?;
    let mut pending = vec![(MapNodeChild::Node(root_index), bounds)];
    while let Some((child, polygon)) = pending.pop() {
        match child {
            MapNodeChild::Subsector(index) => {
                let slot = leaves
                    .get_mut(index)
                    .ok_or(SceneError::InvalidSubsector(index))?;
                *slot = Some(polygon);
            }
            MapNodeChild::Node(index) => {
                let node = nodes
                    .get(index)
                    .ok_or(SceneError::InvalidSubsector(index))?;
                let right = clip_to_node_side(&polygon, node, true);
                let left = clip_to_node_side(&polygon, node, false);
                if right.len() >= 3 {
                    pending.push((node.right, right));
                }
                if left.len() >= 3 {
                    pending.push((node.left, left));
                }
            }
        }
    }
    Ok(leaves)
}

fn map_bounds(
    vertices: &[redlink_resources::MapVertex],
) -> Option<Vec<redlink_resources::MapVertex>> {
    let first = *vertices.first()?;
    let (mut min_x, mut max_x, mut min_y, mut max_y) =
        (first.x, first.x, first.y, first.y);
    for point in vertices {
        min_x = min_x.min(point.x);
        max_x = max_x.max(point.x);
        min_y = min_y.min(point.y);
        max_y = max_y.max(point.y);
    }
    [min_x, max_x, min_y, max_y]
        .iter()
        .all(|value| value.is_finite())
        .then_some(vec![
            redlink_resources::MapVertex { x: min_x - 1.0, y: min_y - 1.0 },
            redlink_resources::MapVertex { x: max_x + 1.0, y: min_y - 1.0 },
            redlink_resources::MapVertex { x: max_x + 1.0, y: max_y + 1.0 },
            redlink_resources::MapVertex { x: min_x - 1.0, y: max_y + 1.0 },
        ])
}

fn clip_to_node_side(
    polygon: &[redlink_resources::MapVertex],
    node: &MapNode,
    keep_right: bool,
) -> Vec<redlink_resources::MapVertex> {
    let mut output = Vec::new();
    let Some(mut previous) = polygon.last().copied() else { return output };
    let mut previous_distance = node_distance(previous, node);
    for current in polygon {
        let current_distance = node_distance(*current, node);
        let previous_inside = if keep_right {
            previous_distance >= 0.0
        } else {
            previous_distance <= 0.0
        };
        let current_inside = if keep_right {
            current_distance >= 0.0
        } else {
            current_distance <= 0.0
        };
        if previous_inside != current_inside {
            let denominator = previous_distance - current_distance;
            if denominator != 0.0 {
                let amount = previous_distance / denominator;
                output.push(redlink_resources::MapVertex {
                    x: previous.x + (current.x - previous.x) * amount,
                    y: previous.y + (current.y - previous.y) * amount,
                });
            }
        }
        if current_inside {
            output.push(*current);
        }
        previous = *current;
        previous_distance = current_distance;
    }
    output
}

fn node_distance(point: redlink_resources::MapVertex, node: &MapNode) -> f64 {
    f64::from(node.dx) * (point.y - f64::from(node.y))
        - f64::from(node.dy) * (point.x - f64::from(node.x))
}

fn convex_subsector(
    segs: &[redlink_resources::MapSeg],
    vertices: &[redlink_resources::MapVertex],
) -> Option<Vec<redlink_resources::MapVertex>> {
    let mut points = Vec::with_capacity(segs.len().checked_mul(2)?);
    for seg in segs {
        points.push(*vertices.get(seg.start)?);
        points.push(*vertices.get(seg.end)?);
    }
    if points.iter().any(|point| !point.x.is_finite() || !point.y.is_finite()) {
        return None;
    }
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup_by(|a, b| a.x == b.x && a.y == b.y);
    if points.len() < 3 {
        return None;
    }

    let mut lower = Vec::with_capacity(points.len());
    for point in &points {
        while lower.len() >= 2 {
            let b = *lower.last()?;
            let a = *lower.get(lower.len() - 2)?;
            if cross(a, b, *point) > 0.0 {
                break;
            }
            lower.pop();
        }
        lower.push(*point);
    }
    let mut upper = Vec::with_capacity(points.len());
    for point in points.iter().rev() {
        while upper.len() >= 2 {
            let b = *upper.last()?;
            let a = *upper.get(upper.len() - 2)?;
            if cross(a, b, *point) > 0.0 {
                break;
            }
            upper.pop();
        }
        upper.push(*point);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    (lower.len() >= 3).then_some(lower)
}

fn cross(
    a: redlink_resources::MapVertex,
    b: redlink_resources::MapVertex,
    c: redlink_resources::MapVertex,
) -> f64 {
    (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)
}

#[allow(
    clippy::too_many_arguments,
    reason = "one plane appends to all scene buffers"
)]
fn append_plane(
    polygon: &[redlink_resources::MapVertex],
    height: i32,
    name: LumpName,
    ceiling: bool,
    flats: &FlatCatalog,
    vertices: &mut Vec<SceneVertex>,
    indices: &mut Vec<u32>,
    materials: &mut Vec<SceneMaterial>,
    batches: &mut Vec<SceneBatch>,
) -> Result<(), SceneError> {
    flats.get(name).ok_or(SceneError::MissingFlat(name))?;
    let base = u32::try_from(vertices.len())
        .map_err(|_| SceneError::TooManyVertices)?;
    for point in polygon {
        let x = finite_f32("subsector X", point.x)?;
        let map_y = finite_f32("subsector Y", point.y)?;
        vertices.push(SceneVertex {
            position: Vec3::new(x, height as f32, -map_y),
            uv: [x / 64.0, -map_y / 64.0],
        });
    }
    let before = indices.len();
    for index in 1..polygon.len() - 1 {
        let middle = base
            + u32::try_from(index).map_err(|_| SceneError::TooManyVertices)?;
        let last = middle + 1;
        if ceiling {
            indices.extend([base, last, middle]);
        } else {
            indices.extend([base, middle, last]);
        }
    }
    let count = u32::try_from(indices.len() - before)
        .map_err(|_| SceneError::TooManyVertices)?;
    let key = SceneMaterial { name, kind: SceneMaterialKind::Flat };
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
