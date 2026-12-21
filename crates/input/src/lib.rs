//! Device-independent gameplay input for the Redlink frontend.

#![forbid(unsafe_code)]

/// An action emitted by a frontend binding.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    Forward,
    Backward,
    Left,
    Right,
    TurnLeft,
    TurnRight,
    /// Doubles the move and turn speed while held.
    Run,
    /// Turns the turn keys into side steps while held.
    Strafe,
    Up,
    Down,
    Use,
    Attack,
    ToggleNoclip,
    /// A number key choosing the weapon in that slot.
    WeaponSlot(u8),
}

/// Semantic movement and look input for one update.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CameraInput {
    /// Forward/backward axis in `-1..=1`.
    pub forward: f32,
    /// Right/left strafe axis in `-1..=1`.
    pub strafe: f32,
    /// Up/down noclip axis in `-1..=1`.
    pub vertical: f32,
    /// Horizontal look delta in radians.
    pub yaw: f32,
    /// Horizontal mouse motion diverted from turning while strafing.
    pub mouse_strafe: f32,
    /// Vertical look delta in radians.
    pub pitch: f32,
}

/// The movement keys held at one moment, for building a tic command.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HeldMovement {
    pub forward: bool,
    pub backward: bool,
    pub strafe_left: bool,
    pub strafe_right: bool,
    pub turn_left: bool,
    pub turn_right: bool,
    pub run: bool,
    pub strafe: bool,
    /// Whether a mouse button holds forward; a key does not count.
    pub mouse_forward: bool,
    /// Whether a mouse button holds strafe; a key does not count.
    pub mouse_strafe: bool,
}

/// Held actions and pending input between session updates.
#[derive(Debug, Default)]
pub struct InputState {
    forward: bool,
    backward: bool,
    left: bool,
    right: bool,
    turn_left: bool,
    turn_right: bool,
    run: bool,
    strafe: bool,
    mouse_forward: bool,
    mouse_strafe: bool,
    up: bool,
    down: bool,
    use_requested: bool,
    attack: bool,
    attack_requested: bool,
    noclip_toggle_requested: bool,
    weapon_slot: Option<u8>,
    requested_yaw: f32,
    look_x: f32,
    look_y: f32,
}

impl InputState {
    /// Records a binding press or release. The frontend filters repeats.
    pub fn set_action(&mut self, action: Action, pressed: bool) {
        match action {
            Action::Forward => self.forward = pressed,
            Action::Backward => self.backward = pressed,
            Action::Left => self.left = pressed,
            Action::Right => self.right = pressed,
            Action::TurnLeft => self.turn_left = pressed,
            Action::TurnRight => self.turn_right = pressed,
            Action::Run => self.run = pressed,
            Action::Strafe => self.strafe = pressed,
            Action::Up => self.up = pressed,
            Action::Down => self.down = pressed,
            Action::Use => self.use_requested |= pressed,
            Action::Attack => {
                self.attack = pressed;
                self.attack_requested |= pressed;
            }
            Action::ToggleNoclip => self.noclip_toggle_requested |= pressed,
            Action::WeaponSlot(slot) if pressed => {
                self.weapon_slot = Some(slot);
            }
            Action::WeaponSlot(_) => {}
        }
    }

    /// Records whether mouse buttons hold forward and strafe, for double
    /// clicks. [`Self::set_action`] still moves the player.
    pub fn set_mouse_movement(&mut self, forward: bool, strafe: bool) {
        self.mouse_forward = forward;
        self.mouse_strafe = strafe;
    }

    /// Accumulates relative mouse motion in device units.
    pub fn add_look_delta(&mut self, x: f32, y: f32) {
        self.look_x += x;
        self.look_y += y;
    }

    /// Turns the view by `radians` on the next update, counterclockwise
    /// seen from above, as relative mouse motion would.
    pub fn add_yaw(&mut self, radians: f32) {
        self.requested_yaw += radians;
    }

    /// Discards pending look motion when the frontend changes capture.
    pub fn clear_look(&mut self) {
        self.requested_yaw = 0.0;
        self.look_x = 0.0;
        self.look_y = 0.0;
    }

    /// Forgets the pending use, attack and look input, which a screen without
    /// a player can't act on. Held keys stay held.
    pub fn discard_requests(&mut self) {
        self.use_requested = false;
        self.attack_requested = false;
        self.clear_look();
    }

    /// The movement keys held now.
    #[must_use]
    pub const fn held_movement(&self) -> HeldMovement {
        HeldMovement {
            forward: self.forward,
            backward: self.backward,
            strafe_left: self.left,
            strafe_right: self.right,
            turn_left: self.turn_left,
            turn_right: self.turn_right,
            run: self.run,
            strafe: self.strafe,
            mouse_forward: self.mouse_forward,
            mouse_strafe: self.mouse_strafe,
        }
    }

    /// Consumes the pending use request.
    pub fn take_use_request(&mut self) -> bool {
        std::mem::take(&mut self.use_requested)
    }

    /// Whether attack is held.
    #[must_use]
    pub const fn attack_held(&self) -> bool {
        self.attack
    }

    /// Consumes the pending attack request.
    pub fn take_attack_request(&mut self) -> bool {
        std::mem::take(&mut self.attack_requested)
    }

    /// Consumes the pending noclip toggle.
    pub fn take_noclip_toggle(&mut self) -> bool {
        std::mem::take(&mut self.noclip_toggle_requested)
    }

    /// Consumes the last weapon slot pressed.
    pub fn take_weapon_slot(&mut self) -> Option<u8> {
        self.weapon_slot.take()
    }

    /// Samples the player controls, reserving mouse strafing for the player view.
    pub fn take_player_input(&mut self, lookstrafe: bool) -> CameraInput {
        let mouse_strafe = if self.strafe || lookstrafe {
            std::mem::take(&mut self.look_x)
        } else {
            0.0
        };
        CameraInput { mouse_strafe, ..self.take_camera_input() }
    }

    /// Samples held movement and consumes the look delta for one update.
    pub fn take_camera_input(&mut self) -> CameraInput {
        let input = CameraInput {
            forward: axis(self.forward, self.backward),
            strafe: axis(self.right, self.left),
            vertical: axis(self.up, self.down),
            yaw: self.requested_yaw - self.look_x * LOOK_RADIANS_PER_UNIT,
            mouse_strafe: 0.0,
            pitch: -self.look_y * LOOK_RADIANS_PER_UNIT,
        };
        self.clear_look();
        input
    }
}

/// View rotation per unit of relative mouse motion.
const LOOK_RADIANS_PER_UNIT: f32 = 0.0025;

fn axis(positive: bool, negative: bool) -> f32 {
    f32::from(u8::from(positive)) - f32::from(u8::from(negative))
}

#[cfg(test)]
mod tests;
