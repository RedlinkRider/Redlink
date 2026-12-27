//! Automap state: which lines the player has mapped, how each line is
//! classified for display, and the map-space view.
//!
//! Classification follows linuxdoom-1.10 `am_map.c` (GPL-2.0). Colours are
//! presentation policy; this module reports semantic [`AutomapLineStyle`]s.

mod marks;
mod view;

pub use marks::{AUTOMAP_MARK_SLOTS, AutomapMarks};
pub use view::{AutomapView, AutomapViewInput};

use crate::level::{MapPoint, PLAYER_RADIUS, RuntimeLevel, RuntimeLine};
use crate::specials::LineAction;

/// Linedef flag: the line is drawn as a one-sided wall on the automap.
const SECRET_LINE: u32 = 0x0020;
/// Linedef flag: the line is never drawn on the automap without a cheat.
const NEVER_DRAWN_LINE: u32 = 0x0080;

/// What a drawn automap line represents.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum AutomapLineStyle {
    /// A one-sided line.
    Wall,
    /// A two-sided line hiding a secret; drawn as a wall unless revealed.
    Secret,
    /// A two-sided teleporter line.
    Teleporter,
    /// A two-sided line whose sides have different floor heights.
    FloorStep,
    /// A two-sided line with equal floors and different ceilings.
    CeilingStep,
    /// A two-sided line with no height change, shown only by the cheat.
    Unchanged,
    /// A line not yet mapped, revealed by the computer map.
    Unmapped,
    /// The player's arrow.
    Player,
    /// A thing's triangle on the things display.
    Thing,
    /// The single point at the centre of the map view.
    Crosshair,
}

/// One automap line in map coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutomapLine {
    /// Map-space start point of the line.
    pub start: MapPoint,
    /// Map-space end point of the line.
    pub end: MapPoint,
    /// Semantic classification used to choose line appearance.
    pub style: AutomapLineStyle,
}

/// Classic automap cheat state, cycled by the map-reveal cheat.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum AutomapCheat {
    #[default]
    /// Do not reveal unmapped lines.
    Off,
    /// Every line is drawn with its full classification.
    Lines,
    /// As [`Self::Lines`], with things drawn too.
    LinesAndThings,
}

impl AutomapCheat {
    /// The next state in the classic off, lines, things cycle.
    /// See the [example](AutomapState).
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Off => Self::Lines,
            Self::Lines => Self::LinesAndThings,
            Self::LinesAndThings => Self::Off,
        }
    }

    const fn reveals_lines(self) -> bool {
        !matches!(self, Self::Off)
    }
}

/// Per-level automap knowledge. This is gameplay state: it belongs with the
/// level and its save data, not with a renderer.
///
/// ```
/// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
/// use redlink_engine::{AutomapCheat, AutomapLineStyle, AutomapState, MapPoint};
/// use redlink_engine::{crosshair, player_arrow, thing_triangles};
///
/// let level = room::level()?;
/// let mut map = AutomapState::new(&level);
/// assert_eq!(map.lines(&level).count(), 0);
///
/// // The renderer reports the lines it drew.
/// assert!(map.mark_visible_lines([0, 1, 2]));
/// assert!(!map.mark_visible_lines([1])); // Nothing new.
/// map.mark_mapped(3);
/// assert!(map.is_mapped(3) && !map.is_mapped(4));
/// assert_eq!(map.mapped_lines().last(), Some(3));
/// let styles: Vec<_> = map.lines(&level).map(|line| line.style).collect();
/// assert_eq!(styles.len(), 4);
/// assert_eq!(styles[2], AutomapLineStyle::CeilingStep); // The door.
///
/// // `IDDT` shows all lines, then things too.
/// map.cheat = map.cheat.next().next();
/// assert_eq!(map.cheat, AutomapCheat::LinesAndThings);
/// let player = MapPoint { x: 0.0, y: 0.0 };
/// // Three lines each for the imp, the stimpack and the player.
/// assert_eq!(thing_triangles(&level, player, 0.0).count(), 9);
/// let drawn = map.lines(&level).chain(player_arrow(player, 0.0)).chain([crosshair(player)]);
/// println!("{} lines", drawn.count());
///
/// map.mark_all_mapped();
/// assert!(map.is_mapped(4));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AutomapState {
    mapped: Vec<u64>,
    line_count: usize,
    /// Whether the computer area map power-up is held.
    pub computer_map: bool,
    /// Current automap reveal mode.
    pub cheat: AutomapCheat,
}

impl AutomapState {
    /// State for `level` with no line mapped yet. See the [example](Self).
    #[must_use]
    pub fn new(level: &RuntimeLevel) -> Self {
        let line_count = level.lines().len();
        Self {
            mapped: vec![0; line_count.div_ceil(64)],
            line_count,
            computer_map: false,
            cheat: AutomapCheat::Off,
        }
    }

    /// Records that a line has been seen. Out-of-range indices are ignored.
    /// See the [example](Self).
    pub fn mark_mapped(&mut self, line: usize) {
        self.map_line(line);
    }

    /// Maps a line and returns whether it was not mapped before.
    fn map_line(&mut self, line: usize) -> bool {
        if line >= self.line_count {
            return false;
        }
        let Some(word) = self.mapped.get_mut(line / 64) else {
            return false;
        };
        let bit = 1 << (line % 64);
        let new = *word & bit == 0;
        *word |= bit;
        new
    }

    /// Records visible level lines and reports whether any became mapped.
    /// See the [example](Self).
    pub fn mark_visible_lines(
        &mut self,
        lines: impl IntoIterator<Item = usize>,
    ) -> bool {
        let mut changed = false;
        for line in lines {
            changed |= self.map_line(line);
        }
        changed
    }

    /// Records every line as seen. See the [example](Self).
    pub fn mark_all_mapped(&mut self) {
        for line in 0..self.line_count {
            self.mark_mapped(line);
        }
    }

    #[must_use]
    /// Whether this level line has been discovered by the player.
    /// See the [example](Self).
    pub fn is_mapped(&self, line: usize) -> bool {
        self.mapped
            .get(line / 64)
            .is_some_and(|word| word & (1 << (line % 64)) != 0)
    }

    /// The lines seen so far, by number. See the [example](Self).
    pub fn mapped_lines(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.line_count).filter(|&line| self.is_mapped(line))
    }

    /// Lines to draw for `level`, classified against its current sector
    /// heights. Moving sectors change classifications between calls.
    /// See the [example](Self).
    pub fn lines<'a>(
        &'a self,
        level: &'a RuntimeLevel,
    ) -> impl Iterator<Item = AutomapLine> + 'a {
        level.lines().enumerate().filter_map(|(index, line)| {
            let style = self.line_style(level, index, line)?;
            Some(AutomapLine { start: line.start, end: line.end, style })
        })
    }

    fn line_style(
        &self,
        level: &RuntimeLevel,
        index: usize,
        line: &RuntimeLine,
    ) -> Option<AutomapLineStyle> {
        let cheating = self.cheat.reveals_lines();
        let never_drawn = line.flags & NEVER_DRAWN_LINE != 0;
        if !cheating && !self.is_mapped(index) {
            return (self.computer_map && !never_drawn)
                .then_some(AutomapLineStyle::Unmapped);
        }
        if never_drawn && !cheating {
            return None;
        }
        let sides = line.front.zip(line.back).and_then(|(front, back)| {
            level.sector(front).zip(level.sector(back))
        });
        let Some((front, back)) = sides else {
            return Some(AutomapLineStyle::Wall);
        };
        // Classic Doom colours only special 39 this way; every teleport
        // special is treated alike here.
        if matches!(line.special.action, LineAction::Teleport(_)) {
            Some(AutomapLineStyle::Teleporter)
        } else if line.flags & SECRET_LINE != 0 {
            Some(if cheating {
                AutomapLineStyle::Secret
            } else {
                AutomapLineStyle::Wall
            })
        } else if front.floor_height != back.floor_height {
            Some(AutomapLineStyle::FloorStep)
        } else if front.ceiling_height != back.ceiling_height {
            Some(AutomapLineStyle::CeilingStep)
        } else {
            cheating.then_some(AutomapLineStyle::Unchanged)
        }
    }
}

/// The classic player arrow at `position`, pointing along `yaw_radians`.
/// See the [example](AutomapState).
#[must_use]
pub fn player_arrow(position: MapPoint, yaw_radians: f64) -> [AutomapLine; 7] {
    // The classic arrow, in units of R = 8 * player radius / 7, pointing
    // along +x.
    const SHAPE: [[(f64, f64); 2]; 7] = [
        [(-0.875, 0.0), (1.0, 0.0)],
        [(1.0, 0.0), (0.5, 0.25)],
        [(1.0, 0.0), (0.5, -0.25)],
        [(-0.875, 0.0), (-1.125, 0.25)],
        [(-0.875, 0.0), (-1.125, -0.25)],
        [(-0.625, 0.0), (-0.875, 0.25)],
        [(-0.625, 0.0), (-0.875, -0.25)],
    ];
    let radius = 8.0 * PLAYER_RADIUS / 7.0;
    let (sin, cos) = yaw_radians.sin_cos();
    let place = |(x, y): (f64, f64)| MapPoint {
        x: position.x + radius * (x * cos - y * sin),
        y: position.y + radius * (x * sin + y * cos),
    };
    SHAPE.map(|[start, end]| AutomapLine {
        start: place(start),
        end: place(end),
        style: AutomapLineStyle::Player,
    })
}

/// The point marking the centre of the map view. Source: `AM_drawCrosshair`.
/// See the [example](AutomapState).
#[must_use]
pub const fn crosshair(center: MapPoint) -> AutomapLine {
    AutomapLine {
        start: center,
        end: center,
        style: AutomapLineStyle::Crosshair,
    }
}

/// How far a thing's triangle reaches ahead of it on the things display.
/// The back corners sit half as far behind and 0.7 of it to each side.
/// Source: `AM_drawThings`.
const THING_TRIANGLE_LENGTH: f64 = 16.0;

/// A triangle for every thing the things display draws: the player at `player`
/// facing `player_yaw_radians`, each live actor and each map thing still in the
/// level, pointing along its angle. Source: `AM_drawThings`.
/// See the [example](AutomapState).
pub fn thing_triangles(
    level: &RuntimeLevel,
    player: MapPoint,
    player_yaw_radians: f64,
) -> impl Iterator<Item = AutomapLine> + '_ {
    let things = level
        .things()
        .filter(|thing| {
            level.thing_spawned(thing.id)
                && !level.thing_collected(thing.id)
                && !level.thing_is_loose(thing.id)
                && level.definitions().static_thing(thing.type_id).is_some()
        })
        .map(|thing| (thing.position, thing.angle_degrees));
    let actors = level
        .actors()
        .filter(|actor| {
            !actor
                .state()
                .is_some_and(|state| state.definition().flags.no_sector)
        })
        .map(|actor| (actor.position(), actor.angle_degrees()));
    things
        .chain(actors)
        .map(|(position, angle)| (position, f64::from(angle).to_radians()))
        .chain(std::iter::once((player, player_yaw_radians)))
        .flat_map(|(position, angle)| thing_triangle(position, angle))
}

fn thing_triangle(position: MapPoint, angle_radians: f64) -> [AutomapLine; 3] {
    let (sin, cos) = angle_radians.sin_cos();
    let place = |along: f64, across: f64| MapPoint {
        x: position.x + along * cos - across * sin,
        y: position.y + along * sin + across * cos,
    };
    let tip = place(THING_TRIANGLE_LENGTH, 0.0);
    let back = -0.5 * THING_TRIANGLE_LENGTH;
    let side = 0.7 * THING_TRIANGLE_LENGTH;
    let left = place(back, side);
    let right = place(back, -side);
    [(tip, left), (left, right), (right, tip)].map(|(start, end)| AutomapLine {
        start,
        end,
        style: AutomapLineStyle::Thing,
    })
}

#[cfg(test)]
mod tests;
