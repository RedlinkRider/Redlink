//! Automap state: which lines the player has mapped, how each line is
//! classified for display, and the map-space view.
//!
//! Classification follows linuxdoom-1.10 `am_map.c` (GPL-2.0). Colours are
//! presentation policy; this module reports semantic [`AutomapLineStyle`]s.

mod marks;
mod view;

pub use marks::{AUTOMAP_MARK_SLOTS, AutomapMarks};
pub use view::{AutomapView, AutomapViewInput};

use crate::map::{MapPoint, RuntimeLevel, RuntimeLine};
use crate::player::PLAYER_RADIUS;
use crate::rules::{ActionFamily, LineAction};
use crate::scene::SurfaceOwner;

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
}

/// One automap line in map coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutomapLine {
    pub start: MapPoint,
    pub end: MapPoint,
    pub style: AutomapLineStyle,
}

/// Classic automap cheat state, cycled by the map-reveal cheat.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum AutomapCheat {
    #[default]
    Off,
    /// Every line is drawn with its full classification.
    Lines,
    /// As [`Self::Lines`], with things drawn too.
    LinesAndThings,
}

impl AutomapCheat {
    /// The next state in the classic off, lines, things cycle.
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
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AutomapState {
    mapped: Vec<u64>,
    line_count: usize,
    /// Whether the computer area map power-up is held.
    pub computer_map: bool,
    pub cheat: AutomapCheat,
}

impl AutomapState {
    /// State for `level` with no line mapped yet.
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

    /// Maps lines from a visible-surface bitset (bit `id % 32` of word
    /// `id / 32`) whose IDs follow [`SurfaceOwner::id`]. A visible wall
    /// maps its line. A visible floor or ceiling maps every line of its
    /// subsector's segs, as the classic renderer marks segs it processes
    /// even when they show no wall. Returns whether any line became mapped.
    pub fn mark_visible(
        &mut self,
        level: &RuntimeLevel,
        words: &[u32],
    ) -> bool {
        let mut changed = false;
        for (index, &word) in words.iter().enumerate() {
            // Words past the u32 ID range cannot hold surface IDs.
            let Some(base) = u32::try_from(index)
                .ok()
                .and_then(|index| index.checked_mul(32))
            else {
                break;
            };
            let mut bits = word;
            while bits != 0 {
                let id = base + bits.trailing_zeros();
                bits &= bits - 1;
                match SurfaceOwner::from_id(id) {
                    SurfaceOwner::Line(line) => changed |= self.map_line(line),
                    SurfaceOwner::Subsector(subsector) => {
                        for line in level.subsector_lines(subsector) {
                            changed |= self.map_line(line);
                        }
                    }
                }
            }
        }
        changed
    }

    /// Records every line as seen.
    pub fn mark_all_mapped(&mut self) {
        for line in 0..self.line_count {
            self.mark_mapped(line);
        }
    }

    #[must_use]
    pub fn is_mapped(&self, line: usize) -> bool {
        self.mapped
            .get(line / 64)
            .is_some_and(|word| word & (1 << (line % 64)) != 0)
    }

    /// Lines to draw for `level`, classified against its current sector
    /// heights. Moving sectors change classifications between calls.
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
        if matches!(
            line.special.action,
            LineAction::Recognized(ActionFamily::Teleport)
        ) {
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

#[cfg(test)]
mod tests;
