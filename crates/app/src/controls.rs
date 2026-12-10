//! Player and camera controls for the running session.

use glam::Vec3;
use redlink_definitions::GameMessage;
use redlink_engine::{
    PLAYER_EYE_HEIGHT, PlayerBody, PlayerCommand, RuntimeLevel, SectorMovers,
    SimulationRate, TicInput, UseOutcome, step_player,
};
use redlink_input::{CameraInput, HeldMovement};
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
    death_eye_height: Option<f64>,
    always_run: bool,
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
        Ok(Self {
            player,
            views: CameraViews::new(initial_view, noclip),
            death_eye_height: None,
            always_run: false,
        })
    }

    /// Selects the other camera without changing gameplay simulation policy.
    pub(super) fn toggle_noclip(&mut self) {
        if self.player.body.is_alive() {
            self.views.toggle();
        }
    }

    /// Toggles the god mode cheat and returns whether it is now on.
    pub(super) fn toggle_god_mode(&mut self) -> bool {
        self.player.body.toggle_god_mode()
    }

    /// Gives every weapon, full ammunition, blue armor and, with `keys`,
    /// every key.
    pub(super) fn give_all_weapons(&mut self, keys: bool) {
        self.player.body.give_all_weapons(keys);
    }

    pub(super) fn select_weapon_slot(&mut self, slot: u8) {
        self.player.body.select_weapon_slot(slot);
    }

    pub(super) fn set_ghost_monsters(&mut self, enabled: bool) {
        self.player.level.set_ghost_monsters(enabled);
    }

    pub(super) fn set_always_run(&mut self, enabled: bool) {
        self.always_run = enabled;
    }

    pub(super) fn noclip_active(&self) -> bool {
        !self.views.player_active()
    }

    pub(super) fn update(
        &mut self,
        input: CameraInput,
        held: HeldMovement,
        use_requested: bool,
        attack: bool,
        elapsed_seconds: f32,
        simulate_gameplay: bool,
    ) -> (Camera, bool, Option<redlink_engine::ExitKind>, Vec<GameMessage>)
    {
        let PlayerController { level, movers, body, view, pitch } =
            &mut self.player;
        let mut view_input = input;
        let mut exit_request = None;
        let mut messages = Vec::new();
        if simulate_gameplay {
            let elapsed = f64::from(elapsed_seconds);
            let player_active = self.views.player_active();
            let alive_before_step = body.is_alive();
            if !alive_before_step && use_requested {
                let skill = level.skill();
                let player_number = body.player_number();
                level.start_new_game(skill);
                let rate = movers.rate();
                **movers = SectorMovers::new(level, rate);
                match PlayerBody::spawn_for_player(level, player_number) {
                    Ok(spawned) => {
                        *body = spawned;
                        *pitch = 0.0;
                        self.death_eye_height = None;
                        self.views.active = ActiveView::Player;
                        if let Some(camera) = camera_from_player(*body, 0.0) {
                            *view = camera;
                            self.views.developer =
                                NoclipController::new(camera, 320.0);
                        }
                        return (*view, true, None, Vec::new());
                    }
                    Err(error) => {
                        warn!(?error, "could not restart the current level");
                    }
                }
            }
            let command = if player_active && alive_before_step {
                PlayerCommand {
                    yaw_delta_radians: f64::from(input.yaw),
                    input: tic_input(held, self.always_run),
                    ..PlayerCommand::default()
                }
            } else {
                PlayerCommand::default()
            };
            body.hold_attack(player_active && alive_before_step && attack);
            let outcome = step_player(
                level,
                movers,
                body,
                command,
                player_active && alive_before_step && use_requested,
                elapsed,
            );
            if let Some(use_outcome) = outcome.use_outcome {
                report_use(use_outcome);
            }
            exit_request = outcome.exit_request;
            messages = outcome.messages;
            if let Some(kind) = exit_request {
                tracing::info!(?kind, "level exit requested");
            }
            if body.is_alive() && player_active {
                *pitch = (*pitch + input.pitch)
                    .clamp(-89.0_f32.to_radians(), 89.0_f32.to_radians());
            }
            if !body.is_alive() {
                if alive_before_step {
                    self.views.active = ActiveView::Player;
                    self.death_eye_height =
                        Some(body.feet_z() + PLAYER_EYE_HEIGHT);
                }
                *pitch = 0.0;
                let eye_height = self
                    .death_eye_height
                    .get_or_insert_with(|| body.feet_z() + PLAYER_EYE_HEIGHT);
                let point = body.position();
                let floor_height = level
                    .point_sector(point)
                    .ok()
                    .and_then(|sector| level.sector(sector))
                    .map_or(body.feet_z(), |sector| sector.floor_height);
                let target = floor_height + 6.0;
                let lowering =
                    35.0 * f64::from(elapsed_seconds.clamp(0.0, 0.25));
                *eye_height = move_towards(*eye_height, target, lowering);
                if let Some(camera) =
                    camera_from_player_at_height(*body, 0.0, *eye_height)
                {
                    *view = camera;
                }
                view_input = CameraInput::default();
            } else {
                self.death_eye_height = None;
                if let Some(camera) = camera_from_player(*body, *pitch) {
                    *view = camera;
                }
            }
        } else if !body.is_alive() {
            view_input = CameraInput::default();
        }
        if !body.is_alive() {
            view_input = CameraInput::default();
        }
        (
            self.views.update(*view, view_input, elapsed_seconds),
            false,
            exit_request,
            messages,
        )
    }

    pub(super) fn campaign_state(
        &self,
    ) -> (
        redlink_engine::SkillLevel,
        redlink_engine::PlayerInventory,
        [[bool; 2]; 3],
        u32,
    ) {
        (
            self.player.level.skill(),
            self.player.body.inventory_for_next_level(),
            self.player.body.keys(),
            self.player.movers.level_tics(),
        )
    }

    /// The gameplay level and body, independent of the selected camera.
    pub(super) fn player(&self) -> Option<(&RuntimeLevel, &PlayerBody)> {
        Some((&self.player.level, &self.player.body))
    }

    /// Writes current render plane heights.
    pub(super) fn plane_heights(&self, out: &mut Vec<f32>) {
        self.player.movers.interpolated_plane_heights(&self.player.level, out);
    }

    /// Fraction of the next world tic elapsed, for drawing moving actors.
    pub(super) fn interpolation_alpha(&self) -> f64 {
        self.player.movers.interpolation_alpha()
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

pub(super) fn tic_input(held: HeldMovement, always_run: bool) -> TicInput {
    TicInput {
        forward: held.forward,
        backward: held.backward,
        strafe_left: held.strafe_left,
        strafe_right: held.strafe_right,
        turn_left: held.turn_left,
        turn_right: held.turn_right,
        run: held.run != always_run,
        strafe: held.strafe,
        ..TicInput::default()
    }
}

fn report_use(outcome: UseOutcome) {
    match outcome {
        UseOutcome::Locked { line, .. } => {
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
    let (_, eye_height, _) = body.view_pose();
    camera_from_player_at_height(body, pitch, eye_height)
}

fn camera_from_player_at_height(
    body: PlayerBody,
    pitch: f32,
    eye_height: f64,
) -> Option<Camera> {
    let (position, _, yaw_radians) = body.view_pose();
    let (position, forward) = player_view_pose(
        position.x,
        position.y,
        eye_height,
        yaw_radians,
        pitch,
    )?;
    Some(Camera { position: position.into(), forward: forward.into() })
}

fn move_towards(value: f64, target: f64, distance: f64) -> f64 {
    if value < target {
        (value + distance).min(target)
    } else {
        (value - distance).max(target)
    }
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
