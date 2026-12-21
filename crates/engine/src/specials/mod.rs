//! What the number of a line or sector special means.
//!
//! [`decode_line_special`] and [`decode_sector_special`] translate a number
//! under a map's format and compatibility profile. The sector movers run the
//! result.

mod action;
mod boom;
mod decode;
pub(crate) mod doom;

pub use action::{
    ActionFamily, Activation, ActiveDoorUse, CeilingAction, DoorAction,
    DoorKind, ExitKind, FloorAction, KeyColor, KeyItem, KeyLock, LightAction,
    LightEffect, LineAction, LineActivator, LineSpecial, PlatformAction,
    SectorDamage, SectorSpecial, SectorTarget, StairAction, SuitProtection,
    TimedDoor, Trigger,
};
pub use decode::{decode_line_special, decode_sector_special};
