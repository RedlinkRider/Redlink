//! Player and camera controls for the running session.

use glam::Vec3;
use redlink_definitions::{GameMessage, MapEntry, Permission};
use redlink_engine::{
    PlayerBody, PlayerCommand, RuntimeLevel, RuntimeSectorId, TicInput,
    UseOutcome, World,
};
use redlink_input::{CameraInput, HeldMovement, InputState};
use redlink_render::mesh::{MapScene, TextureShift, WaterView};
use redlink_render::{CameraPose, RenderError};
use redlink_scene::texture_scrolls;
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

/// What a frame of play asks of the session.
pub(super) struct FrameOutcome {
    pub(super) camera: Camera,
    /// Whether the level restarted for a dead player.
    pub(super) restarted: bool,
    pub(super) exit_request: Option<redlink_engine::ExitKind>,
    pub(super) messages: Vec<GameMessage>,
    /// The songs that lines asked for, in order.
    pub(super) music_changes: Vec<redlink_engine::MusicChange>,
}

/// App-owned gameplay and view state adapted into renderer inputs.
pub(super) struct RuntimeController {
    player: PlayerController,
    views: CameraViews,
    always_run: bool,
    always_allow_fists: bool,
    mouselook: bool,
    /// Whether the map forbids to aim up and down.
    level_aim: bool,
    lookstrafe: bool,
    double_click_use: bool,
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
    world: Box<World>,
    view: Camera,
    pitch: f32,
}

impl RuntimeController {
    pub(super) fn take_sound_events(
        &mut self,
    ) -> impl Iterator<Item = redlink_engine::SoundEvent> + use<> {
        self.player.world.level_mut().take_sound_events()
    }

    /// Current position of a sound origin, for sounds that follow their source.
    pub(super) fn sound_origin_position(
        &self,
        origin: redlink_engine::SoundOrigin,
    ) -> Option<redlink_engine::MapPoint> {
        self.player.world.level().sound_origin_position(origin)
    }

    pub(super) fn sound_listener(&self) -> ([f64; 2], f64) {
        let body = self.player.world.body();
        let position = body.position();
        ([position.x, position.y], body.yaw_radians())
    }

    pub(super) fn new(
        world: Box<World>,
        noclip: bool,
    ) -> Result<Self, RenderError> {
        let initial_view = camera_from_player(&world, 0.0, 1.0)
            .ok_or(RenderError::InvalidCamera)?;
        let player = PlayerController { world, view: initial_view, pitch: 0.0 };
        Ok(Self {
            player,
            views: CameraViews::new(initial_view, noclip),
            always_run: false,
            always_allow_fists: false,
            mouselook: true,
            level_aim: false,
            lookstrafe: false,
            double_click_use: false,
            view_bob: 1.0,
            flickering_lights: true,
        })
    }

    /// Selects the other camera without changing gameplay simulation policy.
    pub(super) fn toggle_noclip(&mut self) {
        if self.player.world.body().is_alive() {
            self.views.toggle();
        }
    }

    /// Toggles the god mode cheat and returns whether it is now on.
    pub(super) fn toggle_god_mode(&mut self) -> bool {
        self.player.world.body_mut().toggle_god_mode()
    }

    pub(super) fn toggle_power(&mut self, power: redlink_engine::BeholdPower) {
        self.player.world.body_mut().toggle_power(power);
    }

    pub(super) fn give_choppers(&mut self) {
        self.player.world.body_mut().give_choppers();
    }

    pub(super) fn toggle_no_clipping(&mut self) -> bool {
        self.player.world.body_mut().toggle_no_clipping()
    }

    /// Gives every weapon, full ammunition, blue armor and, with `keys`,
    /// every key.
    pub(super) fn give_all_weapons(&mut self, keys: bool) {
        self.player.world.body_mut().give_all_weapons(keys);
    }

    pub(super) fn select_weapon_slot(&mut self, slot: u8) {
        self.player
            .world
            .body_mut()
            .select_weapon_slot_with_fists(slot, self.always_allow_fists);
    }

    pub(super) fn set_ghost_monsters(&mut self, enabled: bool) {
        self.player.world.level_mut().set_ghost_monsters(enabled);
    }

    pub(super) fn set_compatibility_flags(
        &mut self,
        flags: redlink_definitions::CompatibilityFlags,
    ) {
        self.player.world.level_mut().set_compatibility_flags(flags);
    }

    pub(super) fn set_always_allow_fists(&mut self, enabled: bool) {
        self.always_allow_fists = enabled;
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

    /// Keeps the player's view level, whatever the setting, where the `entry`
    /// of the map forbids to aim up and down. The free camera still looks
    /// everywhere. Source: `freeaim` in `UMAPINFO`; that it stops the view
    /// too is from Helion.
    pub(super) fn follow_map_entry(&mut self, entry: Option<&MapEntry>) {
        let aim = entry.and_then(|entry| entry.free_aim);
        self.level_aim = aim == Some(Permission::Disallow);
    }

    pub(super) fn set_lookstrafe(&mut self, enabled: bool) {
        self.lookstrafe = enabled;
    }

    /// Sets whether a double click of the forward or strafe mouse button is
    /// a use.
    pub(super) fn set_double_click_use(&mut self, enabled: bool) {
        self.double_click_use = enabled;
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

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn save(&self) -> redlink_engine::SavedWorld {
        self.player.world.save()
    }

    /// How far the player looks up, in radians.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) const fn view_pitch(&self) -> f32 {
        self.player.pitch
    }

    /// Looks up by `pitch` radians, as when the game was saved.
    pub(super) fn restore_view_pitch(&mut self, pitch: f32) {
        self.player.pitch = next_pitch(0.0, pitch, !self.level_aim);
        self.refresh_player_view();
    }

    /// Shows a changed setting in the player's view at once, even while a
    /// menu stops the world.
    fn refresh_player_view(&mut self) {
        let pitch = self.player.pitch;
        let world = &self.player.world;
        if let Some(camera) = camera_from_player(world, pitch, self.view_bob) {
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
    ) -> FrameOutcome {
        let looks_up = self.mouselook && !self.level_aim;
        let PlayerController { world, view, pitch } = &mut self.player;
        let mut view_input = input;
        let mut exit_request = None;
        let mut messages = Vec::new();
        let mut music_changes = Vec::new();
        world.set_paused(!simulate_gameplay);
        if !world.is_paused() {
            let elapsed = f64::from(elapsed_seconds);
            let player_active = self.views.player_active();
            let alive_before_step = world.body().is_alive();
            let clicks = player_active && self.double_click_use;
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
            let command = PlayerCommand {
                mouse_forward_held: clicks && held.mouse_forward,
                mouse_strafe_held: clicks && held.mouse_strafe,
                ..command
            };
            world
                .body_mut()
                .hold_attack(player_active && alive_before_step && attack);
            let outcome =
                world.advance(command, player_active && use_requested, elapsed);
            match outcome.restart {
                Some(Ok(())) => {
                    *pitch = 0.0;
                    if let Some(camera) =
                        camera_from_player(world, 0.0, self.view_bob)
                    {
                        *view = camera;
                        self.views = CameraViews::new(camera, false);
                    }
                    return FrameOutcome {
                        camera: *view,
                        restarted: true,
                        exit_request: None,
                        messages: Vec::new(),
                        music_changes: Vec::new(),
                    };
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
            music_changes = outcome.music_changes;
            if let Some(kind) = exit_request {
                tracing::info!(?kind, "level exit requested");
            }
            if world.body().is_alive() && player_active {
                *pitch = next_pitch(*pitch, input.pitch, looks_up);
            }
            if !world.body().is_alive() {
                if alive_before_step {
                    self.views.active = ActiveView::Player;
                }
                *pitch = 0.0;
                view_input = CameraInput::default();
            }
            if let Some(camera) =
                camera_from_player(world, *pitch, self.view_bob)
            {
                *view = camera;
            }
        } else if !world.body().is_alive() {
            view_input = CameraInput::default();
        }
        if !world.body().is_alive() {
            view_input = CameraInput::default();
        }
        FrameOutcome {
            camera: self.views.update(*view, view_input, elapsed_seconds),
            restarted: false,
            exit_request,
            messages,
            music_changes,
        }
    }

    pub(super) fn campaign_state(
        &self,
    ) -> (redlink_engine::SkillLevel, redlink_engine::PlayerInventory, u32)
    {
        (
            self.player.world.level().skill(),
            self.player.world.body().inventory_for_next_level(),
            self.player.world.movers().level_tics(),
        )
    }

    /// The gameplay level and body, independent of the selected camera.
    pub(super) fn player(&self) -> Option<(&RuntimeLevel, &PlayerBody)> {
        Some((self.player.world.level(), self.player.world.body()))
    }

    /// What the player did in each tic of the last frame.
    pub(super) fn tic_commands(&self) -> &[redlink_engine::TicCommand] {
        self.player.world.tic_commands()
    }

    /// Writes current render plane heights.
    pub(super) fn plane_heights(&self, out: &mut Vec<f32>) {
        let world = &self.player.world;
        world.movers().interpolated_plane_heights(world.level(), out);
    }

    /// Writes how far each texture of `scene` has scrolled.
    pub(super) fn texture_scrolls(
        &self,
        scene: &MapScene,
        view: WaterView,
        out: &mut Vec<TextureShift>,
    ) {
        texture_scrolls(scene, self.player.world.movers(), view, out);
    }

    /// Fraction of the next world tic elapsed, for drawing moving actors.
    pub(super) fn interpolation_alpha(&self) -> f64 {
        self.player.world.movers().interpolation_alpha()
    }

    /// Simulated level time, unchanged while gameplay simulation is stopped.
    pub(super) fn level_tics(&self) -> u32 {
        self.player.world.movers().level_tics()
    }

    pub(super) fn level_seconds(&self) -> f64 {
        self.player.world.movers().level_seconds()
    }

    /// Level time that goes on between tics, for what moves smoothly.
    pub(super) fn smooth_level_seconds(&self) -> f64 {
        let tics = f64::from(self.level_tics()) + self.interpolation_alpha();
        tics / 35.0
    }

    #[cfg(test)]
    pub(super) fn place_player_for_test(
        &mut self,
        position: redlink_engine::MapPoint,
        angle_degrees: u16,
    ) -> bool {
        self.player.world.teleport_player(position, angle_degrees)
    }

    /// Whether a press has exchanged the switch texture of a linedef.
    pub(super) fn switch_toggled(&self, line: usize) -> bool {
        self.player.world.movers().switch_toggled(line)
    }

    /// Writes the light each sector is drawn in: its own, or the steady one
    /// of its effect while flickering lights are off.
    pub(super) fn sector_lights(&self, out: &mut Vec<i32>) {
        out.clear();
        out.extend(
            self.player
                .world
                .level()
                .sectors()
                .map(|sector| sector.light_level),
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
            .or_else(|| {
                Some(self.player.world.level().sector(sector)?.light_level)
            })
    }

    fn steady_lights(
        &self,
    ) -> impl Iterator<Item = (RuntimeSectorId, i32)> + '_ {
        self.player
            .world
            .movers()
            .steady_lights()
            .filter(|_| !self.flickering_lights)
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
    world: &World,
    pitch: f32,
    view_bob: f64,
) -> Option<Camera> {
    let (position, eye_height, yaw_radians) = world.view_pose(view_bob);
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
