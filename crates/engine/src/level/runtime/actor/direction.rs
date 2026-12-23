//! The eight directions a monster walks in.

use serde::{Deserialize, Serialize};

/// Per-axis step of a diagonal move, from the classic tables (47000/65536).
const DIAGONAL: f64 = 47_000.0 / 65_536.0;

/// One of the eight directions a monster walks in. Source: `movedir`.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(crate) enum MoveDirection {
    East,
    NorthEast,
    North,
    NorthWest,
    West,
    SouthWest,
    South,
    SouthEast,
}

impl MoveDirection {
    pub(crate) const fn from_index(index: u8) -> Self {
        match index % 8 {
            0 => Self::East,
            1 => Self::NorthEast,
            2 => Self::North,
            3 => Self::NorthWest,
            4 => Self::West,
            5 => Self::SouthWest,
            6 => Self::South,
            _ => Self::SouthEast,
        }
    }

    pub(crate) const fn index(self) -> u8 {
        self as u8
    }

    pub(crate) const fn opposite(self) -> Self {
        Self::from_index(self.index() + 4)
    }

    pub(crate) const fn step(self) -> (f64, f64) {
        match self {
            Self::East => (1.0, 0.0),
            Self::NorthEast => (DIAGONAL, DIAGONAL),
            Self::North => (0.0, 1.0),
            Self::NorthWest => (-DIAGONAL, DIAGONAL),
            Self::West => (-1.0, 0.0),
            Self::SouthWest => (-DIAGONAL, -DIAGONAL),
            Self::South => (0.0, -1.0),
            Self::SouthEast => (DIAGONAL, -DIAGONAL),
        }
    }
}
