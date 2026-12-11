//! Where a view snapshot stands and looks.

use std::fmt;
use std::str::FromStr;

/// A map point to view from, typed as `X,Y[,Z]`, or pasted as the `IDMYPOS`
/// message or the free-flight camera's position line, which also give the
/// angle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewPoint {
    pub x: f64,
    pub y: f64,
    /// Eye height; `None` stands at the player's eye height above the floor.
    pub z: Option<f64>,
    /// Facing in degrees, counterclockwise from east, when the text gave one.
    pub angle_degrees: Option<f64>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ViewPointError(String);

impl fmt::Display for ViewPointError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}: expected X,Y[,Z], ang=0x...;x,y=(0x...,0x...) \
             or x,y,z=(X,Y,Z) ang=DEGREES",
            self.0
        )
    }
}

impl std::error::Error for ViewPointError {}

impl FromStr for ViewPoint {
    type Err = ViewPointError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let error = || ViewPointError(text.to_owned());
        let lower = text.trim().to_ascii_lowercase();
        if let Some(message) = lower.strip_prefix("ang=") {
            return position_message(message).ok_or_else(error);
        }
        if let Some(line) = lower.strip_prefix("x,y,z=(") {
            return free_flight_line(line).ok_or_else(error);
        }
        let mut values = text.split(',').map(|value| value.trim().parse());
        let (Some(Ok(x)), Some(Ok(y))) = (values.next(), values.next()) else {
            return Err(error());
        };
        let z = values.next().transpose().map_err(|_| error())?;
        if values.next().is_some() {
            return Err(error());
        }
        Ok(Self { x, y, z, angle_degrees: None })
    }
}

/// Reads `0x...;x,y=(0x...,0x...)`: a binary angle and two 16.16 fixed
/// point coordinates. Source: `ST_Responder`.
fn position_message(message: &str) -> Option<ViewPoint> {
    let (angle, rest) = message.split_once(";x,y=(")?;
    let (x, y) = rest.strip_suffix(')')?.split_once(',')?;
    let angle = hex(angle)?;
    let fixed =
        |value| hex(value).map(|bits| f64::from(bits.cast_signed()) / 65536.0);
    Some(ViewPoint {
        x: fixed(x)?,
        y: fixed(y)?,
        z: None,
        angle_degrees: Some(f64::from(angle) * 360.0 / 4_294_967_296.0),
    })
}

/// Reads `X,Y,Z) ang=DEGREES`, the free-flight camera's position line.
fn free_flight_line(line: &str) -> Option<ViewPoint> {
    let (coordinates, angle) = line.split_once(')')?;
    let mut values = coordinates.split(',').map(|value| value.trim().parse());
    let (Some(Ok(x)), Some(Ok(y)), Some(Ok(z)), None) =
        (values.next(), values.next(), values.next(), values.next())
    else {
        return None;
    };
    let angle = angle.trim().strip_prefix("ang=")?.parse().ok()?;
    Some(ViewPoint { x, y, z: Some(z), angle_degrees: Some(angle) })
}

fn hex(text: &str) -> Option<u32> {
    u32::from_str_radix(text.trim().strip_prefix("0x")?, 16).ok()
}

/// A snapshot's size in pixels, typed as `WxH`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SnapshotSize {
    pub width: u32,
    pub height: u32,
}

impl Default for SnapshotSize {
    fn default() -> Self {
        Self { width: 1280, height: 720 }
    }
}

impl fmt::Display for SnapshotSize {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}x{}", self.width, self.height)
    }
}

impl FromStr for SnapshotSize {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let size = text.split_once(['x', 'X']).and_then(|(width, height)| {
            Some(Self {
                width: width.parse().ok()?,
                height: height.parse().ok()?,
            })
        });
        match size {
            Some(size) if size.width > 0 && size.height > 0 => Ok(size),
            _ => {
                Err(format!("{text}: expected WIDTHxHEIGHT, such as 1280x720"))
            }
        }
    }
}
