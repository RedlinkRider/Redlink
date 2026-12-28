//! The moving sectors that monsters watch out for.

use std::collections::{BTreeMap, BTreeSet};

use super::{RuntimeLine, RuntimeSectorId};
use crate::specials::{LineAction, PlatformAction};

/// Which way a ceiling moves.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum CeilingDirection {
    Up,
    Down,
}

/// The ceilings that move and the lifts in use when the tic began.
#[derive(Clone, Debug, Default)]
pub(crate) struct MovingSectors {
    pub(crate) ceilings: BTreeMap<RuntimeSectorId, CeilingDirection>,
    pub(crate) lifts: BTreeSet<RuntimeSectorId>,
}

impl MovingSectors {
    pub(crate) fn refresh(
        &mut self,
        ceilings: impl Iterator<Item = (RuntimeSectorId, CeilingDirection)>,
        lifts: impl Iterator<Item = RuntimeSectorId>,
    ) {
        self.ceilings.clear();
        self.ceilings.extend(ceilings);
        self.lifts.clear();
        self.lifts.extend(lifts);
    }
}

/// The tags of the lines that start platforms and elevators. Source:
/// `P_IsOnLift`.
pub(super) fn lift_tags(lines: &[RuntimeLine]) -> BTreeSet<i32> {
    lines
        .iter()
        .filter(|line| match line.special.action {
            LineAction::Platform(action) => action != PlatformAction::Stop,
            LineAction::Elevator(_) => true,
            _ => false,
        })
        .map(|line| line.tag)
        .filter(|&tag| tag != 0)
        .collect()
}
