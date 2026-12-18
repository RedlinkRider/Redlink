//! The intermission between levels, up to the finale when one follows.
//! Source: `wi_stuff.c`.

mod episode_map;
mod stats;

use redlink_definitions::LumpName;
use redlink_definitions::{GameMission, MapNamingScheme};

use crate::finale::{Finale, FinalePage};
use crate::specials::{FixedStepClock, SimulationRate};
use crate::{MapExitRoute, RuntimeLevel};

pub use episode_map::IntermissionMap;
pub use stats::StatsCount;

/// How long the next location shows without a press. Source:
/// `SHOWNEXTLOCDELAY`.
const NEXT_LOCATION_TICS: u32 = 4 * 35;
/// The pause before leaving. Source: `WI_initNoState`.
const NO_STATE_TICS: u32 = 10;

/// The finished level an intermission reports on.
#[derive(Debug)]
pub struct IntermissionInput<'a> {
    /// Lump name of the level that just ended.
    pub map: LumpName,
    /// Map-name format used by the episode or mission.
    pub naming_scheme: MapNamingScheme,
    /// Game mission supplying intermission text and names.
    pub mission: GameMission,
    /// Exit route chosen from the completed level.
    pub route: MapExitRoute,
    /// Completed runtime level used to calculate results.
    pub level: &'a RuntimeLevel,
    /// Elapsed level time in 35 Hz world tics.
    pub level_tics: u32,
    /// Whether a secret exit was taken this episode, this one included.
    pub did_secret: bool,
}

/// Runs the screens between two levels.
///
/// ```
/// use redlink_engine::{Intermission, IntermissionInput, IntermissionPage};
///
/// fn first_tic(input: &IntermissionInput<'_>) {
///     let mut screen = Intermission::new(input);
///     let outcome = screen.advance(1.0 / 35.0, false);
///     if let IntermissionPage::Stats(stats) = screen.page() {
///         println!("Time shown so far {:?}", stats.seconds());
///     }
///     if let Some(next) = outcome.next_map {
///         println!("Load {next}");
///     }
/// }
/// ```
pub struct Intermission {
    clock: FixedStepClock,
    /// A button press waiting for the next tic.
    pressed: bool,
    stage: Stage,
    stage_tics: u32,
    stats: StatsCount,
    episode_map: Option<IntermissionMap>,
    /// The finale to show after the next location.
    pending_finale: Option<Finale>,
    destination: Option<LumpName>,
    /// Whether the last page is done; it stays up while the next map loads.
    over: bool,
}

impl std::fmt::Debug for Intermission {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Intermission")
            .field("page", &self.page())
            .field("stage_tics", &self.stage_tics)
            .field("destination", &self.destination)
            .field("over", &self.over)
            .finish_non_exhaustive()
    }
}

enum Stage {
    Stats,
    NextLocation,
    /// The next location stands a moment more. Source: `NoState`.
    NoState,
    Finale(Finale),
}

/// What an advance asks of the caller.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct IntermissionOutcome {
    /// Whether the displayed page changed during this advance.
    pub page_changed: bool,
    /// The map to load, reported once.
    pub next_map: Option<LumpName>,
}

/// The page to show.
#[derive(Debug)]
pub enum IntermissionPage<'a> {
    /// Show the completed-level statistics.
    Stats(&'a StatsCount),
    /// Show the destination marker, if a map follows.
    NextLocation {
        /// Name of the next map, if available.
        destination: Option<LumpName>,
        /// Whether to draw the blinking destination pointer.
        pointer_on: bool,
    },
    /// Show the finale page.
    Finale(FinalePage<'a>),
}

impl Intermission {
    #[must_use]
    /// Creates an intermission from the completed-level context.
    pub fn new(input: &IntermissionInput<'_>) -> Self {
        let map = input.map.as_str();
        let destination = input.route.destination;
        let finale = || {
            Finale::new(
                map,
                input.naming_scheme,
                input.mission,
                destination.is_some(),
            )
        };
        // An episode's last map has no intermission. Source: `ga_victory` in
        // `G_DoCompleted`.
        let episode_ends = input.naming_scheme == MapNamingScheme::Episodes
            && map.ends_with("M8");
        Self {
            clock: FixedStepClock::new(SimulationRate::DEFAULT),
            pressed: false,
            stage: if episode_ends {
                Stage::Finale(finale())
            } else {
                Stage::Stats
            },
            stage_tics: 0,
            stats: StatsCount::new(
                [
                    percent(input.level.kill_totals()),
                    percent(input.level.item_totals()),
                    percent(input.level.secret_totals()),
                ],
                input.level_tics / 35,
                redlink_definitions::par_seconds(map).map(u32::from),
            ),
            episode_map: IntermissionMap::new(
                map,
                destination.as_ref().map(LumpName::as_str),
                input.did_secret,
                u64::from(input.level_tics),
            ),
            pending_finale: (!episode_ends
                && input.route.finale_before_destination)
                .then(finale),
            destination,
            over: false,
        }
    }

    /// Runs the tics due after `elapsed_seconds`. A press lasts until the
    /// next tic.
    pub fn advance(
        &mut self,
        elapsed_seconds: f64,
        button: bool,
    ) -> IntermissionOutcome {
        self.pressed |= button;
        let mut outcome = IntermissionOutcome::default();
        for _ in 0..self.clock.advance(elapsed_seconds) {
            if self.over {
                break;
            }
            let button = std::mem::take(&mut self.pressed);
            outcome.page_changed |= self.tic(button);
            if self.over {
                outcome.next_map = self.destination;
            }
        }
        outcome
    }

    #[must_use]
    /// Current page and the data it needs to render.
    pub fn page(&self) -> IntermissionPage<'_> {
        match &self.stage {
            Stage::Stats => IntermissionPage::Stats(&self.stats),
            Stage::NextLocation | Stage::NoState => {
                IntermissionPage::NextLocation {
                    destination: self.destination,
                    pointer_on: self.pointer_on(),
                }
            }
            Stage::Finale(finale) => IntermissionPage::Finale(finale.page()),
        }
    }

    /// Doom's episode map, animated behind the stats and next location.
    #[must_use]
    pub const fn episode_map(&self) -> Option<&IntermissionMap> {
        self.episode_map.as_ref()
    }

    /// Runs one tic and returns whether the page changed.
    fn tic(&mut self, button: bool) -> bool {
        self.stage_tics += 1;
        match &mut self.stage {
            Stage::Stats => self.tic_stats(button),
            Stage::NextLocation => self.tic_next_location(button),
            Stage::NoState => self.tic_no_state(),
            Stage::Finale(finale) => {
                let changed = finale.tic(button);
                self.over = finale.over();
                changed
            }
        }
    }

    /// Counts the statistics up; the button shows them all at once, then
    /// moves on to the next location.
    fn tic_stats(&mut self, button: bool) -> bool {
        let map_changed = self.tic_episode_map();
        if !self.stats.done() {
            if button {
                self.stats.finish();
                return true;
            }
            return self.stats.tic() | map_changed;
        }
        if button {
            if let Some(map) = &mut self.episode_map {
                map.restart(false);
            }
            self.enter(Stage::NextLocation);
        }
        button | map_changed
    }

    /// Blinks the pointer at the next location until the button or the
    /// stage's time ends it.
    fn tic_next_location(&mut self, button: bool) -> bool {
        let map_changed = self.tic_episode_map();
        if button || self.stage_tics >= NEXT_LOCATION_TICS {
            self.enter(Stage::NoState);
            return true;
        }
        map_changed || self.pointer_on() != pointer_shows(self.stage_tics - 1)
    }

    /// Waits out the last pause, then starts the finale or ends.
    fn tic_no_state(&mut self) -> bool {
        let map_changed = self.tic_episode_map();
        if self.stage_tics < NO_STATE_TICS {
            return map_changed;
        }
        if let Some(finale) = self.pending_finale.take() {
            self.enter(Stage::Finale(finale));
            return true;
        }
        self.over = true;
        map_changed
    }

    fn enter(&mut self, stage: Stage) {
        self.stage = stage;
        self.stage_tics = 0;
    }

    fn tic_episode_map(&mut self) -> bool {
        self.episode_map.as_mut().is_some_and(IntermissionMap::tic)
    }

    /// Whether the "you are here" pointer shows. Source: `snl_pointeron`.
    fn pointer_on(&self) -> bool {
        !matches!(self.stage, Stage::NextLocation)
            || pointer_shows(self.stage_tics)
    }
}

/// The pointer's blink on the next location, off at its start. Source:
/// `WI_updateShowNextLoc`.
fn pointer_shows(stage_tics: u32) -> bool {
    stage_tics > 0 && NEXT_LOCATION_TICS.saturating_sub(stage_tics) & 31 < 20
}

/// A tally as a whole percentage; zero when the level has none to count.
fn percent((counted, total): (u32, u32)) -> u32 {
    counted.saturating_mul(100).checked_div(total).unwrap_or_default()
}

#[cfg(test)]
mod tests;
