//! Player controls: held keys, mouse capture, and the player or noclip
//! camera they drive.

use redlink_engine::{
    Camera, CameraInput, NoclipController, PlayerBody, PlayerCommand,
    RuntimeLevel, SectorMovers, SimulationRate, UseOutcome,
};
use sdl3::keyboard::Scancode;
use tracing::warn;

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

    pub(super) fn set_key(&mut self, scancode: Scancode, pressed: bool) {
        match scancode {
            Scancode::W => self.forward = pressed,
            Scancode::S => self.backward = pressed,
            Scancode::A => self.left = pressed,
            Scancode::D => self.right = pressed,
            Scancode::Space => {
                self.up = pressed;
                self.use_requested |= pressed;
            }
            Scancode::E => self.use_requested |= pressed,
            Scancode::LCtrl => self.down = pressed,
            _ => {}
        }
    }

    pub(super) fn take_use_request(&mut self) -> bool {
        std::mem::take(&mut self.use_requested)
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

pub(super) fn set_mouse_capture(
    mouse: &sdl3::mouse::MouseUtil,
    window: &sdl3::video::Window,
    input: &mut InputState,
    captured: bool,
) {
    mouse.set_relative_mouse_mode(window, captured);
    mouse.show_cursor(!captured);
    input.mouse_captured = captured;
}

/// App-owned presentation adapter around either gameplay or developer controls.
pub(super) enum RuntimeController {
    Player {
        level: Box<RuntimeLevel>,
        movers: Box<SectorMovers>,
        body: PlayerBody,
        view: Camera,
        pitch: f32,
    },
    Noclip(NoclipController),
}

impl RuntimeController {
    pub(super) fn new(
        level: RuntimeLevel,
        body: PlayerBody,
        initial_view: Camera,
        noclip: bool,
    ) -> Self {
        let initial_view = camera_from_player(body, initial_view, 0.0);
        if noclip {
            Self::Noclip(NoclipController::new(initial_view, 320.0))
        } else {
            let movers = SectorMovers::new(&level, SimulationRate::DEFAULT);
            Self::Player {
                level: Box::new(level),
                movers: Box::new(movers),
                body,
                view: initial_view,
                pitch: 0.0,
            }
        }
    }

    pub(super) fn update(
        &mut self,
        input: CameraInput,
        use_requested: bool,
        elapsed_seconds: f32,
    ) -> Camera {
        match self {
            Self::Noclip(controller) => {
                controller.update(input, elapsed_seconds);
                controller.camera()
            }
            Self::Player { level, movers, body, view, pitch } => {
                let elapsed = f64::from(elapsed_seconds);
                body.update(
                    level,
                    PlayerCommand {
                        forward: f64::from(input.forward),
                        strafe: f64::from(input.strafe),
                        yaw_delta_radians: f64::from(input.yaw),
                    },
                    elapsed,
                );
                if use_requested {
                    report_use(movers.use_line(level, body));
                }
                movers.advance(level, Some(body), elapsed);
                *pitch = (*pitch + input.pitch)
                    .clamp(-89.0_f32.to_radians(), 89.0_f32.to_radians());
                *view = camera_from_player(*body, *view, *pitch);
                *view
            }
        }
    }

    /// The level and player body, when a player is simulated.
    pub(super) fn player(&self) -> Option<(&RuntimeLevel, &PlayerBody)> {
        match self {
            Self::Player { level, body, .. } => Some((level, body)),
            Self::Noclip(_) => None,
        }
    }

    /// Writes current render plane heights; noclip leaves them unchanged.
    pub(super) fn plane_heights(&self, out: &mut Vec<f32>) {
        if let Self::Player { level, movers, .. } = self {
            movers.interpolated_plane_heights(level, out);
        }
    }

    /// Simulated level time; noclip runs no simulation and stays at zero.
    pub(super) fn level_seconds(&self) -> f64 {
        match self {
            Self::Player { movers, .. } => movers.level_seconds(),
            Self::Noclip(_) => 0.0,
        }
    }

    /// Whether a press has exchanged the switch texture of a linedef.
    pub(super) fn switch_toggled(&self, line: usize) -> bool {
        match self {
            Self::Player { movers, .. } => movers.switch_toggled(line),
            Self::Noclip(_) => false,
        }
    }

    /// Writes current sector light levels; noclip leaves them unchanged.
    pub(super) fn sector_lights(&self, out: &mut Vec<i32>) {
        if let Self::Player { level, .. } = self {
            out.clear();
            out.extend(level.sectors().map(|sector| sector.light_level));
        }
    }
}

fn report_use(outcome: UseOutcome) {
    match outcome {
        UseOutcome::Locked { line } => {
            warn!(line, "keyed doors are not implemented yet");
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

fn camera_from_player(
    body: PlayerBody,
    mut view: Camera,
    pitch: f32,
) -> Camera {
    let (position, eye_height) = body.eye_position();
    let Some((camera_position, camera_forward)) = player_view_pose(
        position.x,
        position.y,
        eye_height,
        body.yaw_radians(),
        pitch,
    ) else {
        return view;
    };
    view.position = camera_position.into();
    view.forward = camera_forward.into();
    view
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
