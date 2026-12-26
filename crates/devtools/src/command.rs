//! The developer tools `redlink dev` runs.

use std::path::PathBuf;

use clap::Subcommand;

use crate::{SnapshotSize, SnapshotSteps, ViewPoint};

fn movement_value(value: &str) -> Result<f64, String> {
    let value: f64 = value
        .parse()
        .map_err(|_| "expected a finite number from -1 to 1".to_owned())?;
    if value.is_finite() && (-1.0..=1.0).contains(&value) {
        Ok(value)
    } else {
        Err("expected a finite number from -1 to 1".to_owned())
    }
}

fn turn_value(value: &str) -> Result<f64, String> {
    let value: f64 = value
        .parse()
        .map_err(|_| "expected finite degrees per tic".to_owned())?;
    if value.is_finite() {
        Ok(value)
    } else {
        Err("expected finite degrees per tic".to_owned())
    }
}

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
    /// List the line specials of the map -warp selects, or of every map: how
    /// many lines have each and what it means there, then exit.
    Specials {
        /// List each line with one of these numbers instead, and the sectors
        /// its tag selects with a spot to stand on.
        #[arg(long = "special", value_name = "N", value_delimiter = ',')]
        numbers: Vec<i32>,
    },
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
    /// Run the selected map and player for TICS tics, then report the result.
    WorldSim {
        #[arg(value_name = "TICS")]
        tics: u32,
        /// Forward movement per tic, from -1 to 1.
        #[arg(long, default_value_t = 0.0, value_parser = movement_value, allow_negative_numbers = true)]
        forward: f64,
        /// Strafe movement per tic, from -1 to 1.
        #[arg(long, default_value_t = 0.0, value_parser = movement_value, allow_negative_numbers = true)]
        strafe: f64,
        /// Turn in degrees per tic.
        #[arg(long, default_value_t = 0.0, value_parser = turn_value, allow_negative_numbers = true)]
        turn: f64,
        /// Use once on the first tic.
        #[arg(long = "use")]
        use_line: bool,
        /// Hold fire throughout.
        #[arg(long)]
        fire: bool,
        /// Play in god mode.
        #[arg(long)]
        god: bool,
        /// Where player one starts.
        #[arg(long, value_name = "X,Y", allow_hyphen_values = true)]
        at: Option<ViewPoint>,
    },
    /// Draw one view of the selected map and its things, without HUD, to a PNG
    /// file without opening a window, then exit.
    Snapshot {
        /// The PNG file to write.
        #[arg(value_name = "OUT.png")]
        output: PathBuf,
        /// Compare the rendered image with an earlier PNG.
        #[arg(long, value_name = "BASE.png")]
        against: Option<PathBuf>,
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
    /// Render sample views of the map -warp selects, or of every map, and
    /// report those with pixels that no surface of the map covers, then exit.
    ViewCoverage {
        /// Number of views to render per map.
        #[arg(
            long,
            value_name = "N",
            default_value_t = 32,
            value_parser = clap::value_parser!(u32).range(1..)
        )]
        views: u32,
        /// Minimum number of uncovered pixels for a view to be listed. The
        /// default excludes isolated pixels along surface edges.
        #[arg(
            long,
            value_name = "PIXELS",
            default_value_t = 10,
            value_parser = clap::value_parser!(u32).range(1..)
        )]
        min_pixels: u32,
        /// View size in pixels.
        #[arg(long, value_name = "WxH", default_value = "640x360")]
        size: SnapshotSize,
    },
    /// Play scripted games and use every special line on each WAD in a
    /// folder, and record digests of how the engine played to OUT, then
    /// exit. Two builds that play the same write the same files.
    Probe {
        /// The folder to write the files to.
        #[arg(value_name = "OUT")]
        output: PathBuf,
        /// The folder of WADs to play.
        #[arg(long, value_name = "DIR", default_value = ".")]
        wads: PathBuf,
        /// An earlier run's folder; report each file that differs from it.
        #[arg(long, value_name = "BASE")]
        against: Option<PathBuf>,
        /// Fewer maps and tics, for a first look.
        #[arg(long)]
        quick: bool,
        /// Only the WADs whose file name contains NAME.
        #[arg(long, value_name = "NAME")]
        only: Option<String>,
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
