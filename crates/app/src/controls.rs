//! Player controls: held keys, mouse capture, and the player or noclip
//! camera they drive.

use glam::Vec3;
use redlink_engine::{
    PlayerBody, PlayerCommand, RuntimeLevel, SectorMovers, SimulationRate,
    UseOutcome,
};
use redlink_render::RenderError;
use tracing::warn;
use winit::keyboard::KeyCode;

/// View pose sent to the renderer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Camera {
    /// Provisional eye position in world space.
    pub position: Vec3,
    /// Unit direction in the horizontal plane.
    pub forward: Vec3,
}

/// Semantic movement and look input for one update.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct CameraInput {
    /// Forward/backward axis in `-1..=1`.
    pub forward: f32,
    /// Right/left strafe axis in `-1..=1`.
    pub strafe: f32,
    /// Up/down noclip axis in `-1..=1`.
    pub vertical: f32,
    /// Horizontal look delta in radians.
    pub yaw: f32,
    /// Vertical look delta in radians.
    pub pitch: f32,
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

#[derive(Debug, Default)]
pub(super) struct InputState {
    pub(super) forward: bool,
    pub(super) backward: bool,
    pub(super) left: bool,
    pub(super) right: bool,
    pub(super) up: bool,
    pub(super) down: bool,
    /// A use press not yet consumed; holding the key does not repeat it.
    pub(super) use_requested: bool,
    /// A noclip toggle press not yet consumed.
    pub(super) noclip_toggle_requested: bool,
    pub(super) look_x: f32,
    pub(super) look_y: f32,
    pub(super) mouse_captured: bool,
    /// Focus was lost while the mouse was captured, so capture resumes when
    /// focus returns. Releasing the mouse with Escape does not set this.
    pub(super) resume_capture: bool,
}

impl InputState {
    /// Drops held keys and pending look input for a focus loss, remembering
    /// whether the mouse was captured. The caller releases the capture.
    pub(super) fn focus_lost(&mut self) {
        *self = Self {
            mouse_captured: self.mouse_captured,
            resume_capture: self.resume_capture || self.mouse_captured,
            ..Self::default()
        };
    }

    /// Reports, once, whether a capture dropped by focus loss should resume.
    pub(super) fn focus_gained(&mut self) -> bool {
        std::mem::take(&mut self.resume_capture)
    }

    pub(super) fn set_key(&mut self, code: KeyCode, pressed: bool) {
        match code {
            KeyCode::KeyW => self.forward = pressed,
            KeyCode::KeyS => self.backward = pressed,
            KeyCode::KeyA => self.left = pressed,
            KeyCode::KeyD => self.right = pressed,
            KeyCode::Space => {
                self.up = pressed;
                self.use_requested |= pressed;
            }
            KeyCode::KeyE => self.use_requested |= pressed,
            KeyCode::KeyN => self.noclip_toggle_requested |= pressed,
            KeyCode::ControlLeft => self.down = pressed,
            _ => {}
        }
    }

    pub(super) fn take_use_request(&mut self) -> bool {
        std::mem::take(&mut self.use_requested)
    }

    pub(super) fn take_noclip_toggle(&mut self) -> bool {
        std::mem::take(&mut self.noclip_toggle_requested)
    }

    pub(super) fn take_camera_input(&mut self) -> CameraInput {
        let input = CameraInput {
            forward: axis(self.forward, self.backward),
            strafe: axis(self.right, self.left),
            vertical: axis(self.up, self.down),
            yaw: -self.look_x * 0.0025,
            pitch: -self.look_y * 0.0025,
        };
        self.look_x = 0.0;
        self.look_y = 0.0;
        input
    }
}

fn axis(positive: bool, negative: bool) -> f32 {
    f32::from(u8::from(positive)) - f32::from(u8::from(negative))
}

/// App-owned presentation adapter around either gameplay or developer controls.
pub(super) struct RuntimeController {
    player: PlayerController,
    mode: ControllerMode,
}

enum ControllerMode {
    Player,
    Noclip(NoclipController),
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
        let mode = if noclip {
            ControllerMode::Noclip(NoclipController::new(initial_view, 320.0))
        } else {
            ControllerMode::Player
        };
        Ok(Self { player, mode })
    }

    /// Switches between physical movement and free flight while retaining
    /// the physical player's state for when noclip is turned off.
    pub(super) fn toggle_noclip(&mut self) {
        self.mode =
            match std::mem::replace(&mut self.mode, ControllerMode::Player) {
                ControllerMode::Player => ControllerMode::Noclip(
                    NoclipController::new(self.player.view, 320.0),
                ),
                ControllerMode::Noclip(_) => ControllerMode::Player,
            };
    }

    pub(super) fn noclip_active(&self) -> bool {
        matches!(self.mode, ControllerMode::Noclip(_))
    }

    pub(super) fn update(
        &mut self,
        input: CameraInput,
        use_requested: bool,
        elapsed_seconds: f32,
    ) -> Camera {
        match &mut self.mode {
            ControllerMode::Noclip(camera) => {
                camera.update(input, elapsed_seconds);
                camera.camera()
            }
            ControllerMode::Player => {
                let PlayerController { level, movers, body, view, pitch } =
                    &mut self.player;
                let elapsed = f64::from(elapsed_seconds);
                body.update_with_crossings(
                    level,
                    PlayerCommand {
                        forward: f64::from(input.forward),
                        strafe: f64::from(input.strafe),
                        yaw_delta_radians: f64::from(input.yaw),
                    },
                    elapsed,
                    |level, body, crossing| {
                        movers.cross_player_line(level, body, crossing)
                    },
                );
                if use_requested {
                    report_use(movers.use_line(level, body));
                }
                if let Some(kind) = movers.take_exit_request() {
                    tracing::info!(?kind, "level exit requested");
                }
                movers.advance(level, Some(body), elapsed);
                *pitch = (*pitch + input.pitch)
                    .clamp(-89.0_f32.to_radians(), 89.0_f32.to_radians());
                if let Some(camera) = camera_from_player(*body, *pitch) {
                    *view = camera;
                }
                *view
            }
        }
    }

    /// The level and player body, when a player is simulated.
    pub(super) fn player(&self) -> Option<(&RuntimeLevel, &PlayerBody)> {
        match &self.mode {
            ControllerMode::Player => {
                Some((&self.player.level, &self.player.body))
            }
            ControllerMode::Noclip(_) => None,
        }
    }

    /// Writes current render plane heights; noclip leaves them unchanged.
    pub(super) fn plane_heights(&self, out: &mut Vec<f32>) {
        if matches!(self.mode, ControllerMode::Player) {
            self.player
                .movers
                .interpolated_plane_heights(&self.player.level, out);
        }
    }

    /// Simulated level time; noclip runs no simulation and stays at zero.
    pub(super) fn level_tics(&self) -> u32 {
        match &self.mode {
            ControllerMode::Player => self.player.movers.level_tics(),
            ControllerMode::Noclip(_) => 0,
        }
    }

    pub(super) fn level_seconds(&self) -> f64 {
        match &self.mode {
            ControllerMode::Player => self.player.movers.level_seconds(),
            ControllerMode::Noclip(_) => 0.0,
        }
    }

    /// Whether a press has exchanged the switch texture of a linedef.
    pub(super) fn switch_toggled(&self, line: usize) -> bool {
        match &self.mode {
            ControllerMode::Player => self.player.movers.switch_toggled(line),
            ControllerMode::Noclip(_) => false,
        }
    }

    /// Writes current sector light levels; noclip leaves them unchanged.
    pub(super) fn sector_lights(&self, out: &mut Vec<i32>) {
        if matches!(self.mode, ControllerMode::Player) {
            out.clear();
            out.extend(
                self.player.level.sectors().map(|sector| sector.light_level),
            );
        }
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
