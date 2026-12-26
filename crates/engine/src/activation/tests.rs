use super::*;
use crate::clock::SimulationRate;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::level::{MapPoint, RuntimeActorSpawn};
use crate::movers::movable_sectors;
use crate::movers::tests::*;
use crate::player::PlayerCommand;
use crate::specials::{ExitKind, KeyColor, KeyItem};

mod keys;
mod switches;
mod teleports;
mod triggers;
