//! What activating a line did.

use crate::level::RuntimeSectorId;
use crate::specials::{ExitKind, KeyLock, SongChange};

/// A line that changes the level's music was set off. The caller knows the
/// textures of the line and the songs there are.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MusicChange {
    /// Index of the linedef in the runtime level.
    pub line: usize,
    /// Whether it was set off from its front. The upper texture of its front
    /// side then names the song, and otherwise the lower one.
    pub from_front: bool,
    /// How the music changes.
    pub change: SongChange,
}

/// Result of one use action.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UseOutcome {
    /// No line lies within reach.
    Nothing,
    /// A wall or closed opening is in the way.
    Blocked {
        /// Index of the linedef encountered by the use trace.
        line: usize,
    },
    /// A manual door started moving.
    DoorStarted {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Sector containing the manual door.
        sector: RuntimeSectorId,
    },
    /// A manual door that was already moving changed course.
    DoorReversed {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Sector containing the manual door.
        sector: RuntimeSectorId,
    },
    /// A switch started doors in `count` tagged sectors.
    DoorsStarted {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Number of sectors where movement started.
        count: usize,
    },
    /// An action started floors in `count` tagged sectors.
    FloorsStarted {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Number of sectors where movement started.
        count: usize,
    },
    /// An action applied to the floor surfaces of `count` tagged sectors,
    /// which it leaves alone where it finds nothing to copy.
    FloorsChanged {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Number of tagged sectors.
        count: usize,
    },
    /// An action started ceilings in `count` tagged sectors.
    CeilingsStarted {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Number of sectors where movement started.
        count: usize,
    },
    /// A platform action started in `count` tagged sectors.
    PlatformsStarted {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Number of sectors where movement started.
        count: usize,
    },
    /// Elevators started in `count` tagged sectors.
    ElevatorsStarted {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Number of sectors where movement started.
        count: usize,
    },
    /// An eligible light action ran, including a switch with no targets.
    LightActionTriggered {
        /// Index of the linedef encountered by the use trace.
        line: usize,
    },
    /// `count` tagged sectors got a colormap.
    ColormapsSet {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Number of sectors.
        count: usize,
    },
    /// A line asked for a song, whether or not it names one.
    MusicChanged {
        /// Index of the linedef encountered by the use trace.
        line: usize,
    },
    /// The level requested a normal or secret exit.
    ExitRequested {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Exit route requested by this switch.
        kind: ExitKind,
    },
    /// An action stopped `count` platforms or crushers.
    MoversStopped {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Number of sectors where movement stopped.
        count: usize,
    },
    /// The player was teleported.
    Teleported {
        /// Index of the linedef encountered by the use trace.
        line: usize,
    },
    /// The action applied but every target was busy, absent or unusable.
    NoEffect {
        /// Index of the linedef encountered by the use trace.
        line: usize,
    },
    /// The special cannot be used from the back of its line.
    WrongSide {
        /// Index of the linedef encountered by the use trace.
        line: usize,
    },
    /// The special fires on crossing or shooting, not on use.
    NotUseActivated {
        /// Index of the linedef encountered by the use trace.
        line: usize,
    },
    /// The player lacks a key required by this door.
    Locked {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Key requirement the player did not meet.
        lock: KeyLock,
    },
    /// A manual door has no back sector or no neighbouring ceiling.
    InvalidDoor {
        /// Index of the linedef encountered by the use trace.
        line: usize,
    },
    /// The special is defined but its action is not implemented.
    Unsupported {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Original linedef special number.
        special: i32,
    },
    /// The active compatibility profile does not define the special.
    Unknown {
        /// Index of the linedef encountered by the use trace.
        line: usize,
        /// Original linedef special number.
        special: i32,
    },
}

impl UseOutcome {
    /// Itself, or [`Self::NoEffect`] when it started nothing in any sector.
    pub(crate) const fn unless_none(self) -> Self {
        match self {
            Self::DoorsStarted { line, count: 0 }
            | Self::FloorsStarted { line, count: 0 }
            | Self::FloorsChanged { line, count: 0 }
            | Self::CeilingsStarted { line, count: 0 }
            | Self::PlatformsStarted { line, count: 0 }
            | Self::ElevatorsStarted { line, count: 0 }
            | Self::ColormapsSet { line, count: 0 } => Self::NoEffect { line },
            started => started,
        }
    }

    /// Whether the action did something, which presses a switch and uses up
    /// a once-only line.
    pub(crate) const fn did_something(self) -> bool {
        matches!(
            self,
            Self::DoorStarted { .. }
                | Self::DoorReversed { .. }
                | Self::DoorsStarted { .. }
                | Self::FloorsStarted { .. }
                | Self::FloorsChanged { .. }
                | Self::CeilingsStarted { .. }
                | Self::PlatformsStarted { .. }
                | Self::ElevatorsStarted { .. }
                | Self::MoversStopped { .. }
                | Self::Teleported { .. }
                | Self::LightActionTriggered { .. }
                | Self::ColormapsSet { .. }
                | Self::MusicChanged { .. }
                | Self::ExitRequested { .. }
        )
    }
}
