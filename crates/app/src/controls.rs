//! Player and camera controls for the running session.

use glam::Vec3;
use redlink_engine::{
    PlayerBody, PlayerCommand, RuntimeLevel, SectorMovers, SimulationRate,
    UseOutcome,
};
use redlink_input::CameraInput;
use redlink_render::RenderError;
use tracing::warn;

/// View pose sent to the renderer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Camera {
    /// Provisional eye position in world space.
    pub position: Vec3,
    /// Unit direction in the horizontal plane.
    pub forward: Vec3,
}

/// Free-flight camera controlled directly by application input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct NoclipController {
    camera: Camera,
    yaw: f32,
    pitch: f32,
    speed: f32,
}

impl NoclipController {
    /// Creates a controller from the map's initial view.
    #[must_use]
    pub fn new(camera: Camera, speed: f32) -> Self {
        let yaw = (-camera.forward.z).atan2(camera.forward.x);
        let pitch = camera.forward.y.asin();
        Self { camera, yaw, pitch, speed }
    }

    /// Advances the camera using elapsed real time and semantic input.
    pub fn update(&mut self, input: CameraInput, elapsed_seconds: f32) {
        self.yaw += input.yaw;
        self.pitch = (self.pitch + input.pitch)
            .clamp(-89.0_f32.to_radians(), 89.0_f32.to_radians());
        let horizontal = self.pitch.cos();
        self.camera.forward = Vec3::new(
            self.yaw.cos() * horizontal,
            self.pitch.sin(),
            -self.yaw.sin() * horizontal,
        );
        let flat_forward = Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin());
        let right = Vec3::new(-flat_forward.z, 0.0, flat_forward.x);
        let movement = flat_forward * input.forward
            + right * input.strafe
            + Vec3::Y * input.vertical;
        self.camera.position += movement.normalize_or_zero()
            * self.speed
            * elapsed_seconds.max(0.0);
    }

    /// Current renderer-facing camera.
    #[must_use]
    pub const fn camera(self) -> Camera {
        self.camera
    }
}

/// App-owned gameplay and view state adapted into renderer inputs.
pub(super) struct RuntimeController {
    player: PlayerController,
    views: CameraViews,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ActiveView {
    Player,
    Developer,
}

/// Retains the gameplay view and free-flight view independently.
pub(super) struct CameraViews {
    developer: NoclipController,
    active: ActiveView,
}

impl CameraViews {
    pub(super) fn new(player_camera: Camera, developer_active: bool) -> Self {
        Self {
            developer: NoclipController::new(player_camera, 320.0),
            active: if developer_active {
                ActiveView::Developer
            } else {
                ActiveView::Player
            },
        }
    }

    pub(super) fn toggle(&mut self) {
        self.active = match self.active {
            ActiveView::Player => ActiveView::Developer,
            ActiveView::Developer => ActiveView::Player,
        };
    }

    fn player_active(&self) -> bool {
        self.active == ActiveView::Player
    }

    pub(super) fn update(
        &mut self,
        player_camera: Camera,
        input: CameraInput,
        elapsed_seconds: f32,
    ) -> Camera {
        match self.active {
            ActiveView::Player => player_camera,
            ActiveView::Developer => {
                self.developer.update(input, elapsed_seconds);
                self.developer.camera()
            }
        }
    }
}

struct PlayerController {
    level: Box<RuntimeLevel>,
    movers: Box<SectorMovers>,
    body: PlayerBody,
    view: Camera,
    pitch: f32,
}

impl RuntimeController {
    pub(super) fn new(
        level: RuntimeLevel,
        body: PlayerBody,
        noclip: bool,
    ) -> Result<Self, RenderError> {
        let initial_view =
            camera_from_player(body, 0.0).ok_or(RenderError::InvalidCamera)?;
        let player = PlayerController {
            movers: Box::new(SectorMovers::new(
                &level,
                SimulationRate::DEFAULT,
            )),
            level: Box::new(level),
            body,
            view: initial_view,
            pitch: 0.0,
        };
        Ok(Self { player, views: CameraViews::new(initial_view, noclip) })
    }

    /// Selects the other camera without changing gameplay simulation policy.
    pub(super) fn toggle_noclip(&mut self) {
        self.views.toggle();
    }

    pub(super) fn noclip_active(&self) -> bool {
        !self.views.player_active()
    }

    pub(super) fn update(
        &mut self,
        input: CameraInput,
        use_requested: bool,
        elapsed_seconds: f32,
        simulate_gameplay: bool,
    ) -> Camera {
        let PlayerController { level, movers, body, view, pitch } =
            &mut self.player;
        if simulate_gameplay {
            let elapsed = f64::from(elapsed_seconds);
            let player_active = self.views.player_active();
            let command = if player_active {
                PlayerCommand {
                    forward: f64::from(input.forward),
                    strafe: f64::from(input.strafe),
                    yaw_delta_radians: f64::from(input.yaw),
                }
            } else {
                PlayerCommand::default()
            };
            body.update_with_crossings(
                level,
                command,
                elapsed,
                |level, body, crossing| {
                    movers.cross_player_line(level, body, crossing)
                },
            );
            if player_active && use_requested {
                report_use(movers.use_line(level, body));
            }
            if let Some(kind) = movers.take_exit_request() {
                tracing::info!(?kind, "level exit requested");
            }
            movers.advance(level, Some(body), elapsed);
            if player_active {
                *pitch = (*pitch + input.pitch)
                    .clamp(-89.0_f32.to_radians(), 89.0_f32.to_radians());
            }
            if let Some(camera) = camera_from_player(*body, *pitch) {
                *view = camera;
            }
        }
        self.views.update(*view, input, elapsed_seconds)
    }

    /// The gameplay level and body, independent of the selected camera.
    pub(super) fn player(&self) -> Option<(&RuntimeLevel, &PlayerBody)> {
        Some((&self.player.level, &self.player.body))
    }

    /// Writes current render plane heights.
    pub(super) fn plane_heights(&self, out: &mut Vec<f32>) {
        self.player.movers.interpolated_plane_heights(&self.player.level, out);
    }

    /// Simulated level time, unchanged while gameplay simulation is stopped.
    pub(super) fn level_tics(&self) -> u32 {
        self.player.movers.level_tics()
    }

    pub(super) fn level_seconds(&self) -> f64 {
        self.player.movers.level_seconds()
    }

    /// Whether a press has exchanged the switch texture of a linedef.
    pub(super) fn switch_toggled(&self, line: usize) -> bool {
        self.player.movers.switch_toggled(line)
    }

    /// Writes current sector light levels.
    pub(super) fn sector_lights(&self, out: &mut Vec<i32>) {
        out.clear();
        out.extend(
            self.player.level.sectors().map(|sector| sector.light_level),
        );
    }
}

fn report_use(outcome: UseOutcome) {
    match outcome {
        UseOutcome::Locked { line } => {
            warn!(line, "door requires a key");
        }
        UseOutcome::Unsupported { line, special } => {
            warn!(line, special, "line special is not implemented yet");
        }
        UseOutcome::Unknown { line, special } => {
            warn!(
                line,
                special, "line special is not defined by the active rules"
            );
        }
        _ => {}
    }
}

fn camera_from_player(body: PlayerBody, pitch: f32) -> Option<Camera> {
    let (position, eye_height) = body.eye_position();
    let (position, forward) = player_view_pose(
        position.x,
        position.y,
        eye_height,
        body.yaw_radians(),
        pitch,
    )?;
    Some(Camera { position: position.into(), forward: forward.into() })
}

pub(super) fn player_view_pose(
    map_x: f64,
    map_y: f64,
    eye_height: f64,
    yaw_radians: f64,
    pitch: f32,
) -> Option<([f32; 3], [f32; 3])> {
    let pitch = f64::from(pitch);
    let horizontal = pitch.cos();
    Some((
        [render_f32(map_x)?, render_f32(eye_height)?, render_f32(-map_y)?],
        [
            render_f32(yaw_radians.cos() * horizontal)?,
            render_f32(pitch.sin())?,
            render_f32(-yaw_radians.sin() * horizontal)?,
        ],
    ))
}

fn render_f32(value: f64) -> Option<f32> {
    (value.is_finite()
        && value >= f64::from(f32::MIN)
        && value <= f64::from(f32::MAX))
    .then_some(value as f32)
}
