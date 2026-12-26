//! Reports the line specials of maps, and where and on what each line acts.

use std::collections::BTreeMap;
use std::io::Write;

use redlink_definitions::MapSidedef;
use redlink_engine::{
    LevelOptions, MapPoint, PLAYER_HEIGHT, PLAYER_RADIUS, RuntimeLevel,
    RuntimeLine, RuntimeSectorId, Trigger,
};
use redlink_resources::{LumpName, ResourceStore};

use crate::DevToolError;
use crate::level::load_level;
use crate::view_coverage::standing_eye;

/// Points tried along each axis of a sector for a spot to stand on.
const GRID: u32 = 15;

/// Lists the specials on each of `maps`: how many lines have each number and
/// what it means there. With `numbers`, lists every line that has one of them
/// instead, each followed by the sectors its tag selects. A map that cannot be
/// loaded is listed with its error.
pub fn write_specials_report(
    resources: &ResourceStore,
    maps: &[LumpName],
    options: LevelOptions,
    numbers: &[i32],
    mut output: impl Write,
) -> Result<(), DevToolError> {
    if numbers.is_empty() {
        writeln!(output, "map\tspecial\tlines\ttrigger\taction")?;
    } else {
        writeln!(
            output,
            "map\tline\tspecial\ttag\tstart\tend\tlength\tfront\tback\t\
             offsets\tupper\tmiddle\tlower"
        )?;
        writeln!(
            output,
            "map\tsector\tfloor\tceiling\tlight\tspecial\tflats\tstand"
        )?;
    }
    for map in maps {
        let name = map.as_str();
        match load_level(resources, *map, options) {
            Ok(loaded) if numbers.is_empty() => {
                write_counts(name, &loaded.level, &mut output)?;
            }
            Ok(loaded) => {
                let sides: Vec<_> = loaded.map.sidedefs().collect();
                write_lines(name, &loaded.level, &sides, numbers, &mut output)?;
            }
            Err(error) => writeln!(output, "{name}\tfailed\t{error}")?,
        }
    }
    Ok(())
}

/// One row for each special number on the map, in ascending order.
fn write_counts(
    map: &str,
    level: &RuntimeLevel,
    output: &mut impl Write,
) -> Result<(), DevToolError> {
    let mut counts = BTreeMap::new();
    for line in level.lines().filter(|line| line.special.raw != 0) {
        counts.entry(line.special.raw).or_insert((0, line.special)).0 += 1;
    }
    for (number, (lines, special)) in counts {
        let trigger =
            special.trigger.map_or_else(|| "-".to_owned(), trigger_text);
        writeln!(
            output,
            "{map}\t{number}\t{lines}\t{trigger}\t{:?}",
            special.action
        )?;
    }
    Ok(())
}

/// How a line starts, how often and by whom, as in `Walk once player`.
fn trigger_text(trigger: Trigger) -> String {
    let mut text = format!("{:?}", trigger.activation);
    text += if trigger.repeatable { " repeat" } else { " once" };
    for (may, who) in
        [(trigger.players, " player"), (trigger.monsters, " monster")]
    {
        if may {
            text += who;
        }
    }
    text
}

/// One row for each line with one of `numbers`, and one for each sector its
/// tag selects.
fn write_lines(
    map: &str,
    level: &RuntimeLevel,
    sides: &[MapSidedef],
    numbers: &[i32],
    output: &mut impl Write,
) -> Result<(), DevToolError> {
    let borders = sector_borders(level);
    let mut sector_rows = BTreeMap::new();
    let chosen = level
        .lines()
        .enumerate()
        .filter(|(_, line)| numbers.contains(&line.special.raw));
    for (index, line) in chosen {
        let sector = |id: Option<RuntimeSectorId>| {
            id.map_or_else(|| "-".to_owned(), |id| id.index().to_string())
        };
        let side = line.front_sidedef.and_then(|side| sides.get(side));
        writeln!(
            output,
            "{map}\tline {index}\t{}\t{}\t{},{}\t{},{}\t{:.1}\t{}\t{}\t\
             {},{}\t{}\t{}\t{}",
            line.special.raw,
            line.tag,
            line.start.x,
            line.start.y,
            line.end.x,
            line.end.y,
            distance(line.start, line.end),
            sector(line.front),
            sector(line.back),
            line.front_offsets[0],
            line.front_offsets[1],
            name(side.and_then(|side| side.upper)),
            name(side.and_then(|side| side.middle)),
            name(side.and_then(|side| side.lower)),
        )?;
        for id in level.tagged_sectors(line.tag) {
            let row = sector_rows
                .entry(id.index())
                .or_insert_with(|| sector_row(level, id, &borders));
            writeln!(output, "{map}\t  sector {row}")?;
        }
    }
    Ok(())
}

fn name(name: Option<LumpName>) -> String {
    name.map_or_else(|| "-".to_owned(), |name| name.as_str().to_owned())
}

/// The lines around each sector, by sector index.
type Borders<'level> = BTreeMap<usize, Vec<&'level RuntimeLine>>;

fn sector_borders(level: &RuntimeLevel) -> Borders<'_> {
    let mut borders = Borders::new();
    for line in level.lines() {
        for side in [line.front, line.back].into_iter().flatten() {
            borders.entry(side.index()).or_default().push(line);
        }
    }
    borders
}

fn sector_row(
    level: &RuntimeLevel,
    id: RuntimeSectorId,
    borders: &Borders<'_>,
) -> String {
    let index = id.index();
    let Some(sector) = level.sector(id) else { return index.to_string() };
    let border = borders.get(&index).map_or(&[][..], Vec::as_slice);
    let stand = standing_spot(level, id, border).map_or_else(
        || "-".to_owned(),
        |spot| format!("{:.0},{:.0}", spot.x, spot.y),
    );
    format!(
        "{index}\t{}\t{}\t{}\t{}\t{},{}\t{stand}",
        sector.floor_height,
        sector.ceiling_height,
        sector.light_level,
        sector.special.raw,
        name(sector.floor_flat),
        name(sector.ceiling_flat),
    )
}

/// The spot in the sector that is farthest from its lines, among a grid of
/// points, or `None` when a player fits on none of them.
fn standing_spot(
    level: &RuntimeLevel,
    id: RuntimeSectorId,
    border: &[&RuntimeLine],
) -> Option<MapPoint> {
    let sector = level.sector(id)?;
    if sector.ceiling_height - sector.floor_height < PLAYER_HEIGHT {
        return None;
    }
    let ends = || border.iter().flat_map(|line| [line.start, line.end]);
    let low_x = ends().map(|point| point.x).reduce(f64::min)?;
    let low_y = ends().map(|point| point.y).reduce(f64::min)?;
    let high_x = ends().map(|point| point.x).reduce(f64::max)?;
    let high_y = ends().map(|point| point.y).reduce(f64::max)?;
    let steps = || (1..=GRID).map(|step| f64::from(step) / f64::from(GRID + 1));
    let mut spots: Vec<_> = steps()
        .flat_map(|x| steps().map(move |y| (x, y)))
        // Whole units, as printed.
        .map(|(x, y)| MapPoint {
            x: (low_x + (high_x - low_x) * x).round(),
            y: (low_y + (high_y - low_y) * y).round(),
        })
        .filter(|&point| level.point_sector(point) == Ok(id))
        .map(|point| {
            let room = border
                .iter()
                .map(|line| distance_to_line(point, line))
                .fold(f64::INFINITY, f64::min);
            (room, point)
        })
        .filter(|&(room, _)| room >= PLAYER_RADIUS)
        .collect();
    spots.sort_by(|(one, _), (other, _)| other.total_cmp(one));
    // The last check traces lines across the map, so the best spot goes first.
    spots
        .into_iter()
        .map(|(_, point)| point)
        .find(|&point| standing_eye(level, point).is_some())
}

fn distance(from: MapPoint, to: MapPoint) -> f64 {
    (to.x - from.x).hypot(to.y - from.y)
}

fn distance_to_line(point: MapPoint, line: &RuntimeLine) -> f64 {
    let (dx, dy) = (line.end.x - line.start.x, line.end.y - line.start.y);
    let along = (point.x - line.start.x) * dx + (point.y - line.start.y) * dy;
    let length_squared = dx * dx + dy * dy;
    let part = if length_squared > 0.0 {
        (along / length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let nearest =
        MapPoint { x: line.start.x + dx * part, y: line.start.y + dy * part };
    distance(point, nearest)
}

#[cfg(test)]
mod tests;
