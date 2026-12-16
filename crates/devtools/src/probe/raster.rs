//! Positions, shots, sight and line crossings on a dense raster over each
//! map, after the map's first two seconds.

use std::fmt::Write as _;

use redlink_engine::{
    ActorId, ActorTracePoint, LevelOptions, MapPoint, PlayerBody,
    PlayerCommand, PositionQueryInput, RuntimeLevel, SectorMovers, SightBody,
    SimulationRate, SkillLevel, check_position, line_crossings, query_position,
    step_player, trace_actors,
};

use super::digest::Digest;
use super::{Game, Probe};

/// The bodies asked about at each point: radius, height, and whether a
/// missile.
const BODIES: [(f64, f64, bool); 5] = [
    (16.0, 56.0, false),
    (20.0, 56.0, false),
    (64.0, 100.0, false),
    (6.0, 8.0, true),
    (128.0, 110.0, false),
];

/// Maps of each WAD the raster covers.
const MAPS: usize = 2;

/// The map's lines' bounding box.
#[derive(Clone, Copy)]
struct Area {
    min: MapPoint,
    max: MapPoint,
}

impl Area {
    fn of(level: &RuntimeLevel) -> Self {
        let mut area = Self {
            min: MapPoint { x: f64::MAX, y: f64::MAX },
            max: MapPoint { x: f64::MIN, y: f64::MIN },
        };
        for line in level.lines() {
            for point in [line.start, line.end] {
                area.min.x = area.min.x.min(point.x);
                area.min.y = area.min.y.min(point.y);
                area.max.x = area.max.x.max(point.x);
                area.max.y = area.max.y.max(point.y);
            }
        }
        area
    }

    /// A point picked by `k`, spread over the area, as the far end of long
    /// traces.
    fn far_point(self, k: usize) -> MapPoint {
        let thousandths = |prime: usize| {
            f64::from(u32::try_from((k * prime) % 1000).unwrap_or(0))
        };
        MapPoint {
            x: self.min.x
                + (self.max.x - self.min.x) * thousandths(7919) / 1000.0,
            y: self.min.y
                + (self.max.y - self.min.y) * thousandths(104_729) / 1000.0,
        }
    }
}

/// One digest per kind of question.
#[derive(Clone, Copy)]
struct Digests {
    sector: Digest,
    check: Digest,
    query: Digest,
    trace: Digest,
    sight: Digest,
    cross: Digest,
    subsector: Digest,
}

pub(super) fn raster(probe: &Probe, game: &Game) -> String {
    let mut text = String::new();
    let maps = if probe.quick { 1 } else { MAPS };
    for &map in game.maps.iter().take(maps) {
        let options = LevelOptions {
            skill: SkillLevel::from_number(4),
            ..LevelOptions::default()
        };
        let Ok(loaded) = game.load(map, options) else { continue };
        let mut level = loaded.level;
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        let Ok(mut body) = PlayerBody::spawn(&level) else { continue };
        for _ in 0..70 {
            step_player(
                &mut level,
                &mut movers,
                &mut body,
                PlayerCommand::default(),
                false,
                SimulationRate::DEFAULT.step_seconds(),
            );
        }
        let rows = if probe.quick { 40.0 } else { 140.0 };
        let (points, digests) = ask_everywhere(&level, rows);
        let _ = writeln!(
            text,
            "{} {points} points sector {:016x} check {:016x} query {:016x} \
             trace {:016x} sight {:016x} cross {:016x} sub {:016x}",
            map.as_str(),
            digests.sector.value(),
            digests.check.value(),
            digests.query.value(),
            digests.trace.value(),
            digests.sight.value(),
            digests.cross.value(),
            digests.subsector.value()
        );
    }
    text
}

/// Asks every question at `rows` by `rows` points of the map, each also
/// paired with the point before and a far point. Returns the number of
/// points.
fn ask_everywhere(level: &RuntimeLevel, rows: f64) -> (usize, Digests) {
    let area = Area::of(level);
    let step_x = (area.max.x - area.min.x) / rows;
    let step_y = (area.max.y - area.min.y) / rows;
    let mut digests = Digests {
        sector: Digest::new(),
        check: Digest::new(),
        query: Digest::new(),
        trace: Digest::new(),
        sight: Digest::new(),
        cross: Digest::new(),
        subsector: Digest::new(),
    };
    let actors: Vec<ActorId> = level.actors().map(|actor| actor.id()).collect();
    let mut previous: Option<(MapPoint, f64)> = None;
    let mut k = 0;
    let mut y = area.min.y + 0.37;
    while y < area.max.y {
        let mut x = area.min.x + 0.71;
        while x < area.max.x {
            let point = MapPoint { x, y };
            let sector = level.point_sector(point);
            digests.sector.debug(&sector);
            let floor = sector
                .ok()
                .and_then(|sector| level.sector(sector))
                .map_or(0.0, |sector| sector.floor_height);
            digests.check.debug(&check_position(level, point));
            let ignore = actors.get(k % actors.len().max(1)).copied();
            let raise = f64::from(u32::try_from(k % 3).unwrap_or(0)) * 12.0;
            for (radius, height, missile) in BODIES {
                digests.query.debug(&query_position(
                    level,
                    PositionQueryInput {
                        position: point,
                        feet_z: floor + raise,
                        radius,
                        height,
                        ignore_actor: if k % 2 == 0 { ignore } else { None },
                        missile,
                    },
                ));
            }
            if let Some((before, before_floor)) = previous {
                let far = area.far_point(k);
                ask_between(
                    level,
                    &mut digests,
                    (before, before_floor),
                    far,
                    (point, floor),
                );
            }
            previous = Some((point, floor));
            k += 1;
            x += step_x;
        }
        y += step_y;
    }
    for subsector in 0..level.sectors().len().min(4000) {
        let lines: Vec<_> = level.subsector_lines(subsector).collect();
        digests.subsector.debug(&lines);
    }
    (k, digests)
}

/// Traces, sight and crossings from the point before and from a far point
/// to `point`.
fn ask_between(
    level: &RuntimeLevel,
    digests: &mut Digests,
    (before, before_floor): (MapPoint, f64),
    far: MapPoint,
    (point, floor): (MapPoint, f64),
) {
    let target = ActorTracePoint { position: point, z: floor + 20.0 };
    let seen = SightBody { position: point, feet_z: floor, height: 56.0 };
    digests.trace.debug(&trace_actors(
        level,
        ActorTracePoint { position: before, z: before_floor + 32.0 },
        target,
        None,
    ));
    let viewer =
        SightBody { position: before, feet_z: before_floor, height: 56.0 };
    digests.sight.flag(level.check_sight(viewer, seen));
    for crossing in line_crossings(level, before, point) {
        digests.cross.debug(&crossing);
    }
    let far_viewer = SightBody { position: far, feet_z: 0.0, height: 56.0 };
    digests.sight.flag(level.check_sight(far_viewer, seen));
    for crossing in line_crossings(level, far, point) {
        digests.cross.debug(&crossing);
    }
    digests.trace.debug(&trace_actors(
        level,
        ActorTracePoint { position: far, z: 40.0 },
        target,
        None,
    ));
}
