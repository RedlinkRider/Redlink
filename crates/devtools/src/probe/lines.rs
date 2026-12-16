//! Special lines: each is used, shot, crossed by anything and crossed by the
//! player, and the level then runs on for seven seconds.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use redlink_engine::{
    LevelOptions, LineActivator, LineCrossing, MapPoint, PlayerBody,
    PlayerCommand, PlayerStepOutcome, RuntimeLevel, RuntimeLine, SectorMovers,
    SimulationRate, SkillLevel, step_player,
};

use super::digest::{Digest, deep};
use super::{Game, Probe};

/// At most about this many lines per map, after one of each special.
const LINES_PER_MAP: usize = 300;

/// How the player meets a line.
#[derive(Clone, Copy)]
enum Meeting {
    Use,
    Shoot,
    Cross,
    WalkOver,
}

const MEETINGS: [Meeting; 4] =
    [Meeting::Use, Meeting::Shoot, Meeting::Cross, Meeting::WalkOver];

pub(super) fn lines(probe: &Probe, game: &Game) -> String {
    let mut text = String::new();
    let tics = if probe.quick { 40 } else { 250 };
    let maps = if probe.quick { 2 } else { usize::MAX };
    for &map in game.maps.iter().take(maps) {
        let options = LevelOptions {
            skill: SkillLevel::from_number(3),
            no_monsters: true,
            ..LevelOptions::default()
        };
        let Ok(loaded) = game.load(map, options) else { continue };
        let mut base = loaded.level;
        let base_movers = SectorMovers::new(&mut base, SimulationRate::DEFAULT);
        let specials = chosen_lines(&base);
        let mut map_digest = Digest::new();
        for &index in &specials {
            let Some(line) = base.line(index).cloned() else { continue };
            let mut digest = Digest::new();
            for (mode, meeting) in MEETINGS.into_iter().enumerate() {
                let mut level = base.clone();
                let mut movers = base_movers.clone();
                let Ok(mut body) = PlayerBody::spawn(&level) else { continue };
                if (index + mode) % 2 == 0 {
                    body.give_all_weapons(true);
                }
                let first_draw = level.random_draws();
                let events = meet(
                    &mut level,
                    &mut movers,
                    &mut body,
                    (index, &line),
                    meeting,
                );
                digest.text(&events);
                run_on(&mut level, &mut movers, &mut body, tics, &mut digest);
                digest.number(level.random_draws() - first_draw);
                digest.player(&body);
                digest.actors(&level);
                digest.text(&deep(&level, &movers, &body));
            }
            let _ = writeln!(
                text,
                "{} line {index} {:?} {:016x}",
                map.as_str(),
                line.special.action,
                digest.value()
            );
            map_digest.number(digest.value());
        }
        let _ = writeln!(
            text,
            "{} {} special lines {:016x}",
            map.as_str(),
            specials.len(),
            map_digest.value()
        );
    }
    text
}

/// One line of each special, and of the others an even spread of at most
/// about [`LINES_PER_MAP`].
fn chosen_lines(level: &RuntimeLevel) -> Vec<usize> {
    let all: Vec<usize> = level
        .lines()
        .enumerate()
        .filter(|(_, line)| line.special.raw != 0)
        .map(|(index, _)| index)
        .collect();
    let stride = all.len().div_ceil(LINES_PER_MAP).max(1);
    let mut kinds = BTreeSet::new();
    all.iter()
        .enumerate()
        .filter(|&(order, &index)| {
            let raw = level.line(index).map(|line| line.special.raw);
            kinds.insert(raw) || order % stride == 0
        })
        .map(|(_, &index)| index)
        .collect()
}

/// Meets `line` as `meeting` says and returns what happened, as text.
fn meet(
    level: &mut RuntimeLevel,
    movers: &mut SectorMovers,
    body: &mut PlayerBody,
    (index, line): (usize, &RuntimeLine),
    meeting: Meeting,
) -> String {
    let mut events = String::new();
    match meeting {
        Meeting::Use => {
            if let Some((spot, angle)) = in_front(line) {
                let _ = write!(
                    events,
                    "tp{} ",
                    body.teleport_to(level, spot, angle)
                );
            }
            let _ = write!(
                events,
                "{:?} ",
                movers.use_line_from_front(level, index, body)
            );
            let _ = write!(events, "{:?} ", movers.use_line(level, body));
        }
        Meeting::Shoot => {
            let by_player =
                movers.shoot_line(level, index, LineActivator::Player);
            let by_monster =
                movers.shoot_line(level, index, LineActivator::Monster);
            let _ = write!(events, "{by_player} {by_monster} ");
        }
        Meeting::Cross => {
            movers.cross_line(
                level,
                LineCrossing { line: index, from_front: true },
            );
            movers.cross_line(
                level,
                LineCrossing { line: index, from_front: false },
            );
        }
        Meeting::WalkOver => {
            if let Some((spot, angle)) = in_front(line) {
                let _ = write!(
                    events,
                    "tp{} ",
                    body.teleport_to(level, spot, angle)
                );
                let crossing = LineCrossing { line: index, from_front: true };
                let outcome = movers.cross_player_line(level, body, crossing);
                let _ = write!(events, "{outcome:?} ");
            }
        }
    }
    events
}

/// Runs the level for `tics` with the player standing still, digesting
/// each outcome that is not empty and the sectors and movers every fifth
/// tic and the last.
fn run_on(
    level: &mut RuntimeLevel,
    movers: &mut SectorMovers,
    body: &mut PlayerBody,
    tics: u64,
    digest: &mut Digest,
) {
    let step = SimulationRate::DEFAULT.step_seconds();
    for tic in 0..tics {
        let outcome = step_player(
            level,
            movers,
            body,
            PlayerCommand::default(),
            false,
            step,
        );
        if outcome != PlayerStepOutcome::default() {
            digest.debug(&outcome);
            digest.number(tic);
        }
        if tic % 5 == 0 || tic + 1 == tics {
            digest.sectors(level);
            digest.movers(level, movers);
        }
    }
}

/// A spot 20 units in front of the middle of `line`, and the angle that
/// faces the line from there; none for a line shorter than a unit.
fn in_front(line: &RuntimeLine) -> Option<(MapPoint, u16)> {
    let dx = line.end.x - line.start.x;
    let dy = line.end.y - line.start.y;
    let length = (dx * dx + dy * dy).sqrt();
    if length < 1.0 {
        return None;
    }
    // The front is on the right of start to end.
    let (normal_x, normal_y) = (dy / length, -dx / length);
    let spot = MapPoint {
        x: (line.start.x + line.end.x) / 2.0 + normal_x * 20.0,
        y: (line.start.y + line.end.y) / 2.0 + normal_y * 20.0,
    };
    let facing =
        (-normal_y).atan2(-normal_x).to_degrees().rem_euclid(360.0).round()
            as u16
            % 360;
    Some((spot, facing))
}
