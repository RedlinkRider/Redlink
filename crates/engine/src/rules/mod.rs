//! Game rules that interpret map specials.
//!
//! This module owns the format-independent meaning of line and sector
//! specials, the compatibility profiles that select a meaning, and the
//! per-scheme translators. It depends on decoded resource data only;
//! runtime state and movers consume its output.

mod action;
mod profile;
mod translate;

pub use action::{
    ActionFamily, Activation, ActiveDoorUse, DoorAction, DoorKind, KeyColor,
    KeyItem, KeyLock, LightEffect, LineAction, LineSpecial, SectorDamage,
    SectorSpecial, SectorTarget, SuitProtection, TimedDoor, Trigger,
};
pub use profile::{CompatLevel, CompatibilityProfile, GameFamily};
pub use translate::{translate_line_special, translate_sector_special};
