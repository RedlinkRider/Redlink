//! The developer tools `redlink dev` runs.

use std::path::PathBuf;

use clap::Subcommand;

use crate::{SnapshotSize, SnapshotSteps, ViewPoint};

/// One developer tool and its own options. The game options select what it
/// works on.
#[derive(Clone, Debug, PartialEq, Subcommand)]
pub enum DevCommand {
    /// Report the base IWAD's directory, then exit.
    Iwad,
    /// Report the graphics adapters available without a window, then exit.
    Gpu,
    /// Build the selected map's scene and report its plane geometry, then
    /// exit.
    MapGeometry,
    /// Run the selected map's actors for TICS tics with player one standing
    /// still, report their states and movement, then exit.
    ActorSim {
        #[arg(value_name = "TICS")]
        tics: u32,
        /// Player one holds fire throughout, so its shots wake monsters.
        #[arg(long)]
        fire: bool,
        /// Player one plays in god mode, so the fight goes on.
        #[arg(long)]
        god: bool,
        /// Where player one starts instead: X,Y, or the IDMYPOS message or
        /// the free-flight camera's x,y,z line pasted whole.
        #[arg(long, value_name = "X,Y", allow_hyphen_values = true)]
        at: Option<ViewPoint>,
    },
    /// Draw one view of the selected map, without HUD or things, to a PNG
    /// file without opening a window, then exit.
    Snapshot {
        /// The PNG file to write.
        #[arg(value_name = "OUT.png")]
        output: PathBuf,
        /// Where to stand: X,Y[,Z], or the IDMYPOS message or the
        /// free-flight camera's x,y,z line pasted whole.
        /// Without Z, the eye is 41 units above the floor.
        #[arg(long, value_name = "X,Y[,Z]", allow_hyphen_values = true)]
        at: ViewPoint,
        /// Facing in degrees, counterclockwise from east. Defaults to the
        /// pasted angle, else east.
        #[arg(long, value_name = "DEGREES", allow_negative_numbers = true)]
        angle: Option<f64>,
        /// Degrees to look above the horizon; negative looks down.
        #[arg(
            long,
            value_name = "DEGREES",
            default_value_t = 0.0,
            allow_negative_numbers = true
        )]
        pitch: f64,
        /// Image size in pixels.
        #[arg(long, value_name = "WxH", default_value_t = SnapshotSize::default())]
        size: SnapshotSize,
        /// Horizontal field of view of a 4:3 view, in degrees.
        #[arg(long, value_name = "DEGREES", default_value_t = 90.0)]
        fov: f32,
        #[command(flatten)]
        steps: SnapshotSteps,
    },
    /// Play with frame-time statistics every five seconds and vsync off.
    FrameStats {
        /// Turn the view 45 degrees after each summary.
        #[arg(long)]
        turn: bool,
        /// Player one holds fire throughout, so its shots wake monsters.
        #[arg(long)]
        fire: bool,
        /// Player one plays in god mode, so the fight goes on.
        #[arg(long)]
        god: bool,
    },
}
