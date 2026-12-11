//! The developer tools `redlink dev` runs.

use clap::Subcommand;

/// One developer tool and its own options. The game options select what it
/// works on.
#[derive(Clone, Debug, Eq, PartialEq, Subcommand)]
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
    },
    /// Play with frame-time statistics every five seconds and vsync off.
    FrameStats {
        /// Turn the view 45 degrees after each summary.
        #[arg(long)]
        turn: bool,
    },
}
