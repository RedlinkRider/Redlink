//! Player and camera controls for the running session.

use glam::Vec3;
use redlink_definitions::GameMessage;
use redlink_engine::{
    PlayerBody, PlayerCommand, RuntimeLevel, RuntimeSectorId, SectorMovers,
    SimulationRate, TicInput, UseOutcome, step_player,
};
use redlink_input::{CameraInput, HeldMovement, InputState};
use redlink_render::{CameraPose, RenderError};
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
    always_run: bool,
    mouselook: bool,
    lookstrafe: bool,
    /// How much the view bobs, from 0 to 1.
    view_bob: f64,
    /// Whether flickering sectors are drawn in their changing light.
    flickering_lights: bool,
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
        mut level: RuntimeLevel,
        body: PlayerBody,
        noclip: bool,
    ) -> Result<Self, RenderError> {
        let initial_view = camera_from_player(body, 0.0, 1.0)
            .ok_or(RenderError::InvalidCamera)?;
        let player = PlayerController {
            movers: Box::new(SectorMovers::new(
                &mut level,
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
            always_run: false,
            mouselook: true,
            lookstrafe: false,
            view_bob: 1.0,
            flickering_lights: true,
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

    pub(super) fn toggle_power(&mut self, power: redlink_engine::BeholdPower) {
        self.player.body.toggle_power(power);
    }

    pub(super) fn give_choppers(&mut self) {
        self.player.body.give_choppers();
    }

    pub(super) fn toggle_no_clipping(&mut self) -> bool {
        self.player.body.toggle_no_clipping()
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

    pub(super) fn set_compatibility_flags(
        &mut self,
        flags: redlink_definitions::CompatibilityFlags,
    ) {
        self.player.level.set_compatibility_flags(flags);
    }

    pub(super) fn set_always_run(&mut self, enabled: bool) {
        self.always_run = enabled;
    }

    /// Turns looking up and down on or off; off levels the player's view.
    pub(super) fn set_mouselook(&mut self, enabled: bool) {
        self.mouselook = enabled;
        if !enabled {
            self.player.pitch = 0.0;
            self.refresh_player_view();
        }
    }

    pub(super) fn set_lookstrafe(&mut self, enabled: bool) {
        self.lookstrafe = enabled;
    }

    pub(super) fn sample_mouse(&self, input: &mut InputState) -> CameraInput {
        if self.views.player_active() {
            input.take_player_input(self.lookstrafe)
        } else {
            input.take_camera_input()
        }
    }

    pub(super) fn set_view_bob(&mut self, scale: f64) {
        self.view_bob = scale;
        self.refresh_player_view();
    }

    pub(super) fn set_flickering_lights(&mut self, shown: bool) {
        self.flickering_lights = shown;
    }

    /// Shows a changed setting in the player's view at once, even while a
    /// menu stops the world.
    fn refresh_player_view(&mut self) {
        let PlayerController { body, pitch, .. } = self.player;
        if let Some(camera) = camera_from_player(body, pitch, self.view_bob) {
            self.player.view = camera;
        }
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
            let command = if player_active && alive_before_step {
                PlayerCommand {
                    yaw_delta_radians: f64::from(input.yaw),
                    // G_BuildTiccmd adds twice the horizontal mouse motion.
                    mouse_strafe: 2.0 * f64::from(input.mouse_strafe),
                    pitch_radians: f64::from(*pitch),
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
                player_active && use_requested,
                elapsed,
            );
            match outcome.restart {
                Some(Ok(())) => {
                    *pitch = 0.0;
                    if let Some(camera) =
                        camera_from_player(*body, 0.0, self.view_bob)
                    {
                        *view = camera;
                        self.views = CameraViews::new(camera, false);
                    }
                    return (*view, true, None, Vec::new());
                }
                Some(Err(error)) => {
                    warn!(?error, "could not restart the current level");
                }
                None => {}
            }
            if let Some(use_outcome) = outcome.use_outcome {
                report_use(use_outcome);
            }
            exit_request = outcome.exit_request;
            messages = outcome.messages;
            if let Some(kind) = exit_request {
                tracing::info!(?kind, "level exit requested");
            }
            if body.is_alive() && player_active {
                *pitch = next_pitch(*pitch, input.pitch, self.mouselook);
            }
            if !body.is_alive() {
                if alive_before_step {
                    self.views.active = ActiveView::Player;
                }
                *pitch = 0.0;
                view_input = CameraInput::default();
            }
            if let Some(camera) =
                camera_from_player(*body, *pitch, self.view_bob)
            {
                *view = camera;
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
    ) -> (redlink_engine::SkillLevel, redlink_engine::PlayerInventory, u32)
    {
        (
            self.player.level.skill(),
            self.player.body.inventory_for_next_level(),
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

    /// Writes the light each sector is drawn in: its own, or the steady one
    /// of its effect while flickering lights are off.
    pub(super) fn sector_lights(&self, out: &mut Vec<i32>) {
        out.clear();
        out.extend(
            self.player.level.sectors().map(|sector| sector.light_level),
        );
        for (sector, light) in self.steady_lights() {
            if let Some(drawn) = out.get_mut(sector.index()) {
                *drawn = light;
            }
        }
    }

    /// The light one sector is drawn in, as in [`Self::sector_lights`].
    pub(super) fn sector_light(&self, sector: RuntimeSectorId) -> Option<i32> {
        self.steady_lights()
            .filter(|(lit, _)| *lit == sector)
            .last()
            .map(|(_, light)| light)
            .or_else(|| Some(self.player.level.sector(sector)?.light_level))
    }

    fn steady_lights(
        &self,
    ) -> impl Iterator<Item = (RuntimeSectorId, i32)> + '_ {
        self.player.movers.steady_lights().filter(|_| !self.flickering_lights)
    }
}

/// The pitch after `delta` of mouse motion; level without mouselook.
pub(super) fn next_pitch(pitch: f32, delta: f32, mouselook: bool) -> f32 {
    if mouselook {
        (pitch + delta).clamp(-89.0_f32.to_radians(), 89.0_f32.to_radians())
    } else {
        0.0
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

fn camera_from_player(
    body: PlayerBody,
    pitch: f32,
    view_bob: f64,
) -> Option<Camera> {
    let (position, eye_height, yaw_radians) = body.view_pose_with_bob(view_bob);
    let pose = CameraPose::from_map(
        position.x,
        position.y,
        eye_height,
        yaw_radians,
        f64::from(pitch),
    )
    .ok()?;
    Some(Camera {
        position: pose.position.into(),
        forward: pose.forward.into(),
    })
}
