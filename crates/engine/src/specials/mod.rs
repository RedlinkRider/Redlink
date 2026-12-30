//! What the number of a line or sector special means.
//!
//! [`decode_line_special`] and [`decode_sector_special`] translate a number
//! under a map's format and compatibility profile. The sector movers run the
//! result.

mod action;
pub(crate) mod boom;
mod decode;
pub(crate) mod doom;
mod id24;

pub use action::{
    Activation, ActiveDoorUse, CeilingAction, CeilingMove, CeilingTarget,
    CrusherAction, CrusherSound, DeadlyFloor, DoorAction, DoorKind,
    ElevatorTarget, ExitKind, FlatPlacement, FloorAction, FloorTarget,
    KeyColor, KeyItem, KeyLock, LiftAction, LiftTarget, LightAction,
    LightEffect, LineAction, LineActivator, LineSpecial, LitPlane, PlacedFlats,
    PlaneDirection, PlatformAction, PushAction, ScrollAction, ScrollDrive,
    ScrollEffect, SectorDamage, SectorSpecial, SectorTarget, SongChange,
    SpecialChange, StairAction, SuitProtection, SurfaceChange, SurfaceModel,
    TeleportAction, TimedDoor, Trigger,
};
pub use decode::{decode_line_special, decode_sector_special};
