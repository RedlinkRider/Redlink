//! What of a level's deep water a camera sees.

use redlink_engine::{MapPoint, RuntimeLevel, RuntimeSectorId};
use redlink_render::CameraPose;
use redlink_render::mesh::{MapScene, WaterView};

/// Where `camera` is in the deep water of its sector. `plane_heights` are those
/// of the level's planes and `scene` its mesh. See the [crate example](crate).
#[must_use]
pub fn water_view(
    scene: &MapScene,
    level: &RuntimeLevel,
    camera: &CameraPose,
    plane_heights: &[f32],
) -> WaterView {
    let [x, eye, z] = camera.position;
    let at = MapPoint { x: f64::from(x), y: -f64::from(z) };
    level.point_sector(at).map_or(WaterView::Between, |sector| {
        scene.water_view(sector.index(), eye, plane_heights)
    })
}

/// The sector whose light falls on what stands in `sector`: its control sector
/// while the eye is below or above the water. Source: `R_AddSprites`, which
/// takes the light that `R_FakeFlat` gives. See the [crate example](crate).
#[must_use]
pub fn lighting_sector(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
    view: WaterView,
) -> RuntimeSectorId {
    match view {
        WaterView::Between => sector,
        WaterView::Above | WaterView::Below => {
            level.control_sector(sector).unwrap_or(sector)
        }
    }
}
