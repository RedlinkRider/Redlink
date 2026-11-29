use glam::Vec3;
use redlink_resources::{
    DecodedMap, MapFormat, MapLinedef, MapSector, MapSidedef,
};
use thiserror::Error;

const PLAYER_ONE_START: u16 = 1;
const DOOM_EYE_HEIGHT: f32 = 41.0;

/// One CPU-side vertex ready for renderer upload.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneVertex {
    /// Right-handed world position: map X, height, negative map Y.
    pub position: Vec3,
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

/// Static proof-of-concept scene derived from a validated map.
#[derive(Clone, Debug, PartialEq)]
pub struct MapScene {
    /// Wall vertices.
    pub vertices: Vec<SceneVertex>,
    /// Triangle indices into [`Self::vertices`].
    pub indices: Vec<u32>,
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
}

/// Builds untextured vertical wall spans and a provisional starting camera.
///
/// One-sided lines produce a floor-to-ceiling wall. Two-sided lines produce
/// lower and upper spans only where adjacent sector heights differ, preserving
/// the opening between them. Floors, ceilings and texture selection remain
/// later scene-building phases.
pub fn build_map_scene(map: &DecodedMap) -> Result<MapScene, SceneError> {
    if map.format() != MapFormat::Doom {
        return Err(SceneError::UnsupportedMapFormat(map.format()));
    }
    let vertices: Vec<_> = map.vertices().collect();
    let sidedefs: Vec<_> = map.sidedefs().collect();
    let sectors: Vec<_> = map.sectors().collect();
    let mut scene_vertices = Vec::new();
    let mut indices = Vec::new();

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
        )?;
    }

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

    Ok(MapScene { vertices: scene_vertices, indices, camera })
}

fn append_line_walls(
    line: MapLinedef,
    start: redlink_resources::MapVertex,
    end: redlink_resources::MapVertex,
    sidedefs: &[MapSidedef],
    sectors: &[MapSector],
    vertices: &mut Vec<SceneVertex>,
    indices: &mut Vec<u32>,
) -> Result<(), SceneError> {
    let front = line.front.and_then(|index| sidedefs.get(index));
    let back = line.back.and_then(|index| sidedefs.get(index));
    let front_sector = front.and_then(|side| sectors.get(side.sector));
    let back_sector = back.and_then(|side| sectors.get(side.sector));

    match (front_sector, back_sector) {
        (Some(first), Some(second)) => {
            if first.floor_height < second.floor_height {
                append_span(
                    start,
                    end,
                    first.floor_height,
                    second.floor_height,
                    vertices,
                    indices,
                )?;
            } else {
                append_span(
                    end,
                    start,
                    second.floor_height,
                    first.floor_height,
                    vertices,
                    indices,
                )?;
            }
            if first.ceiling_height > second.ceiling_height {
                append_span(
                    start,
                    end,
                    second.ceiling_height,
                    first.ceiling_height,
                    vertices,
                    indices,
                )?;
            } else {
                append_span(
                    end,
                    start,
                    first.ceiling_height,
                    second.ceiling_height,
                    vertices,
                    indices,
                )?;
            }
        }
        (Some(sector), None) | (None, Some(sector)) => append_span(
            start,
            end,
            sector.floor_height,
            sector.ceiling_height,
            vertices,
            indices,
        )?,
        (None, None) => {}
    }
    Ok(())
}

fn append_span(
    start: redlink_resources::MapVertex,
    end: redlink_resources::MapVertex,
    bottom: i32,
    top: i32,
    vertices: &mut Vec<SceneVertex>,
    indices: &mut Vec<u32>,
) -> Result<(), SceneError> {
    if bottom >= top || (start.x == end.x && start.y == end.y) {
        return Ok(());
    }
    let base = u32::try_from(vertices.len())
        .map_err(|_| SceneError::TooManyVertices)?;
    let x1 = finite_f32("vertex X", start.x)?;
    let z1 = -finite_f32("vertex Y", start.y)?;
    let x2 = finite_f32("vertex X", end.x)?;
    let z2 = -finite_f32("vertex Y", end.y)?;
    let bottom = bottom as f32;
    let top = top as f32;
    vertices.extend([
        SceneVertex { position: Vec3::new(x1, bottom, z1) },
        SceneVertex { position: Vec3::new(x2, bottom, z2) },
        SceneVertex { position: Vec3::new(x2, top, z2) },
        SceneVertex { position: Vec3::new(x1, top, z1) },
    ]);
    indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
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
