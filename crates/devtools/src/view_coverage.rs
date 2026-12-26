//! Reports the pixels of world views that no surface of the map covers.

use std::io::Write;

use redlink_engine::{
    DoomPlayerNumber, LevelOptions, MapPoint, PLAYER_EYE_HEIGHT, PLAYER_HEIGHT,
    RuntimeLevel, SectorMovers, SimulationRate, line_crossings,
};
use redlink_render::{
    CameraPose, Renderer, RendererSelection, Screenshot, SurfaceSize,
};
use redlink_resources::{LumpName, ResourceStore};

use crate::DevToolError;
use crate::level::load_level_scene;
use crate::snapshot::upload_level;
use crate::viewpoint::SnapshotSize;

/// Parameters of a view coverage report.
#[derive(Clone, Debug, PartialEq)]
pub struct ViewCoverageRun {
    /// Views rendered per map.
    pub views: u32,
    /// Minimum number of uncovered pixels for a view to be listed.
    pub min_pixels: u32,
    pub size: SnapshotSize,
    pub renderer: RendererSelection,
}

/// One view to render.
#[derive(Clone, Copy, Debug, PartialEq)]
struct View {
    at: MapPoint,
    eye: f64,
    angle_degrees: f64,
    pitch_degrees: f64,
}

#[derive(Default)]
struct MapResult {
    views: usize,
    /// Uncovered pixel count and view, in descending order of the count.
    incomplete: Vec<(u32, View)>,
}

/// Renders views of each of `maps` in its initial state and lists those with
/// uncovered pixels. A map that cannot be rendered is listed with its error.
pub fn write_view_coverage_report(
    resources: &ResourceStore,
    maps: &[LumpName],
    options: LevelOptions,
    run: &ViewCoverageRun,
    mut output: impl Write,
) -> Result<(), DevToolError> {
    let mut renderer = Renderer::new_headless(
        SurfaceSize::new(run.size.width, run.size.height),
        run.renderer,
    )?;
    renderer.set_screen_blocks(12);
    renderer.set_transparent_background(true);

    let (mut views, mut incomplete_views) = (0, 0);
    let (mut incomplete_maps, mut failed_maps) = (0, 0);
    writeln!(output, "map\tpixels\tview\tpitch")?;
    for map in maps {
        let name = map.as_str();
        let result =
            match check_map(&mut renderer, resources, *map, options, run) {
                Ok(result) => result,
                Err(error) => {
                    failed_maps += 1;
                    writeln!(output, "{name}\tfailed\t{error}")?;
                    continue;
                }
            };
        views += result.views;
        incomplete_views += result.incomplete.len();
        incomplete_maps += usize::from(!result.incomplete.is_empty());
        for (pixels, view) in result.incomplete {
            writeln!(
                output,
                "{name}\t{pixels}\tx,y,z=({},{},{}) ang={}\t{}",
                view.at.x,
                view.at.y,
                view.eye,
                view.angle_degrees,
                view.pitch_degrees,
            )?;
        }
        output.flush()?;
    }
    writeln!(
        output,
        "{incomplete_views} of {views} views have uncovered pixels, on \
         {incomplete_maps} of {} maps; maps not rendered: {failed_maps}",
        maps.len()
    )?;
    Ok(())
}

fn check_map(
    renderer: &mut Renderer<'_>,
    resources: &ResourceStore,
    map: LumpName,
    options: LevelOptions,
    run: &ViewCoverageRun,
) -> Result<MapResult, DevToolError> {
    let mut level = load_level_scene(resources, map, options)?;
    let movers =
        SectorMovers::new(&mut level.loaded.level, SimulationRate::DEFAULT);
    upload_level(renderer, resources, &level, &movers)?;

    let mut result = MapResult::default();
    for view in views(&level.loaded.level, run.views as usize) {
        let camera = CameraPose::from_map(
            view.at.x,
            view.at.y,
            view.eye,
            view.angle_degrees.to_radians(),
            view.pitch_degrees.to_radians(),
        )?;
        renderer.set_camera_pose(camera, movers.level_tics())?;
        let pixels = uncovered_pixels(&renderer.screenshot()?);
        result.views += 1;
        if pixels >= run.min_pixels {
            result.incomplete.push((pixels, view));
        }
    }
    result.incomplete.sort_by_key(|(pixels, _)| std::cmp::Reverse(*pixels));
    Ok(result)
}

/// Number of pixels that no draw call covered.
fn uncovered_pixels(screenshot: &Screenshot) -> u32 {
    let (pixels, _) = screenshot.rgba.as_chunks::<4>();
    pixels.iter().filter(|[.., alpha]| *alpha == 0).count() as u32
}

/// Up to `count` views: from player one's start, then from things spread
/// evenly over the map's list, where a player has room to stand.
fn views(level: &RuntimeLevel, count: usize) -> Vec<View> {
    let start = level
        .player_start(DoomPlayerNumber::One)
        .and_then(|start| Some((start, standing_eye(level, start.position)?)))
        .map(|(start, eye)| View {
            at: start.position,
            eye,
            angle_degrees: f64::from(start.angle_degrees),
            pitch_degrees: 0.0,
        });
    let places: Vec<_> = level
        .things()
        .filter_map(|thing| {
            Some((thing.position, standing_eye(level, thing.position)?))
        })
        .collect();
    let wanted = count.saturating_sub(usize::from(start.is_some()));
    let spread = wanted.min(places.len());
    let from_things = (0..spread).filter_map(|index| {
        let &(at, eye) = places.get(index * places.len() / spread)?;
        let (angle_degrees, pitch_degrees) = facing(index);
        Some(View { at, eye, angle_degrees, pitch_degrees })
    });
    start.into_iter().chain(from_things).collect()
}

/// A different compass direction for each of eight successive views, half of
/// them level, and the other pitches for the next eight.
fn facing(index: usize) -> (f64, f64) {
    let pitch = match (index + index / 8) % 4 {
        1 => -30.0,
        3 => 30.0,
        _ => 0.0,
    };
    ((index * 135 % 360) as f64, pitch)
}

/// The eye height of a player standing at `point`, or `None` outside the map
/// and where the ceiling is too low to stand.
pub(crate) fn standing_eye(
    level: &RuntimeLevel,
    point: MapPoint,
) -> Option<f64> {
    let sector = level.sector(level.point_sector(point).ok()?)?;
    (sector.ceiling_height - sector.floor_height >= PLAYER_HEIGHT
        && is_inside(level, point))
    .then_some(sector.floor_height + PLAYER_EYE_HEIGHT)
}

/// Whether `point` is in a sector. The BSP gives every point a subsector,
/// even outside the map, so this asks for a sector in each of four directions.
fn is_inside(level: &RuntimeLevel, point: MapPoint) -> bool {
    [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
        .into_iter()
        .all(|direction| sector_toward(level, point, direction))
}

/// Whether the first line from `point` in a direction has a sector on the
/// near side. Lines with one sector on both sides don't count: they bound
/// nothing, and may also lie outside the map.
pub(crate) fn sector_toward(
    level: &RuntimeLevel,
    point: MapPoint,
    (dx, dy): (f64, f64),
) -> bool {
    const REACH: f64 = 65_536.0;
    let far = MapPoint { x: point.x + dx * REACH, y: point.y + dy * REACH };
    line_crossings(level, point, far)
        .filter_map(|crossing| {
            let line = level.line(crossing.line)?;
            let near = if crossing.from_front { line.front } else { line.back };
            (line.front != line.back).then_some(near)
        })
        .next()
        .is_some_and(|near| near.is_some())
}

#[cfg(test)]
mod tests;
