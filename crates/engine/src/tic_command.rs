//! The player's classic per-tic command: move amounts and turning built from
//! held keys, the way the original gathers them once per tic.

use serde::{Deserialize, Serialize};

/// Forward move per tic while walking and running. Source: `forwardmove`.
const FORWARD_MOVE: (i16, i16) = (25, 50);
/// Side move per tic while walking and running. Source: `sidemove`.
const SIDE_MOVE: (i16, i16) = (24, 40);
/// Turn per tic in 1/65536 of a turn: walking, running and the slow start.
/// Source: `angleturn`.
const TURN: (i16, i16) = (640, 1280);
/// The slow start's turn per tic.
const SLOW_TURN: i16 = 320;
/// Largest move a command carries. Source: `MAXPLMOVE`.
const MAX_MOVE: i8 = 50;
/// Tics a turn key must be held before the full turn speed. Source:
/// `SLOWTURNTICS`.
const SLOW_TURN_TICS: u32 = 6;
/// Most idle tics between the changes of a button in a double click.
/// Source: `dclicktime` in `G_BuildTiccmd`.
const DOUBLE_CLICK_TICS: u32 = 20;

/// What the player holds down for one tic.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TicInput {
    /// Move forward for this tic.
    pub forward: bool,
    /// Move backward for this tic.
    pub backward: bool,
    /// Strafe left for this tic.
    pub strafe_left: bool,
    /// Strafe right for this tic.
    pub strafe_right: bool,
    /// Turn left, or strafe left when strafing.
    pub turn_left: bool,
    /// Turn right, or strafe right when strafing.
    pub turn_right: bool,
    /// Use running movement and turning speeds.
    pub run: bool,
    /// Turns the turn keys into side moves. Source: the strafe key.
    pub strafe: bool,
    /// Hold the attack button for this tic.
    pub attack: bool,
    /// Press the use action for this tic.
    pub use_action: bool,
}

/// One tic of player intent. Source: `ticcmd_t`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TicCommand {
    /// Forward move, negative backward.
    pub forward_move: i8,
    /// Side move, negative to the left.
    pub side_move: i8,
    /// Turn in 1/65536 of a turn, positive to the left.
    pub turn: i16,
    /// Whether the command attacks this tic.
    pub attack: bool,
    /// Whether the command activates use this tic.
    pub use_action: bool,
}

/// Builds tic commands, remembering how long a turn key has been held.
#[derive(
    Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize,
)]
pub struct TicCommandBuilder {
    turn_held_tics: u32,
}

impl TicCommandBuilder {
    /// The command for one tic of `input`. Source: `G_BuildTiccmd`.
    ///
    /// Use one builder per player. Releasing both turn keys resets the
    /// turn acceleration.
    ///
    /// ```
    /// use redlink_engine::{TicCommandBuilder, TicInput};
    ///
    /// let mut builder = TicCommandBuilder::default();
    /// let left = TicInput { turn_left: true, ..Default::default() };
    /// let first = builder.build(left).turn;
    /// for _ in 0..5 {
    ///     builder.build(left);
    /// }
    /// assert!(builder.build(left).turn > first);
    /// builder.build(TicInput::default());
    /// assert_eq!(builder.build(left).turn, first);
    /// ```
    pub fn build(&mut self, input: TicInput) -> TicCommand {
        let pick = |(walk, run)| if input.run { run } else { walk };
        let mut forward = 0_i16;
        let mut side = 0_i16;
        let mut turn = 0_i16;
        if input.turn_left || input.turn_right {
            if self.turn_held_tics < SLOW_TURN_TICS {
                self.turn_held_tics += 1;
            }
        } else {
            self.turn_held_tics = 0;
        }
        let turn_step = if self.turn_held_tics < SLOW_TURN_TICS {
            SLOW_TURN
        } else {
            pick(TURN)
        };
        let side_step = pick(SIDE_MOVE);
        let forward_step = pick(FORWARD_MOVE);
        if input.strafe {
            side += side_step * i16::from(input.turn_right)
                - side_step * i16::from(input.turn_left);
        } else {
            turn += turn_step * i16::from(input.turn_left)
                - turn_step * i16::from(input.turn_right);
        }
        forward += forward_step * i16::from(input.forward)
            - forward_step * i16::from(input.backward);
        side += side_step * i16::from(input.strafe_right)
            - side_step * i16::from(input.strafe_left);
        TicCommand {
            forward_move: clamp_move(forward),
            side_move: clamp_move(side),
            turn,
            attack: input.attack,
            use_action: input.use_action,
        }
    }
}

/// Counts the clicks of one mouse button, once per tic. Source:
/// `dclickstate`, `dclicks` and `dclicktime` in `G_BuildTiccmd`.
#[derive(
    Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize,
)]
pub(crate) struct DoubleClick {
    /// The button's last counted state.
    held: bool,
    clicks: u8,
    /// Tics since the counted state last changed.
    tics: u32,
}

impl DoubleClick {
    /// Counts one tic with the button `held` or not, and returns whether it
    /// completes a double click.
    pub(crate) fn tic(&mut self, held: bool) -> bool {
        if held != self.held && self.tics > 1 {
            self.held = held;
            self.clicks += u8::from(held);
            if self.clicks == 2 {
                self.clicks = 0;
                return true;
            }
            self.tics = 0;
        } else {
            self.tics = self.tics.saturating_add(1);
            if self.tics > DOUBLE_CLICK_TICS {
                self.clicks = 0;
                // QUIRK: a button still held counts as pressed anew on the
                // next tic, so letting go and pressing once soon after is a
                // double click, as in `G_BuildTiccmd`.
                self.held = false;
            }
        }
        false
    }

    /// Forgets the clicks counted so far.
    pub(crate) const fn clear(&mut self) {
        self.clicks = 0;
    }
}

pub(crate) fn clamp_move(amount: i16) -> i8 {
    let limit = i16::from(MAX_MOVE);
    i8::try_from(amount.clamp(-limit, limit)).unwrap_or(0)
}

#[cfg(test)]
mod tests;
