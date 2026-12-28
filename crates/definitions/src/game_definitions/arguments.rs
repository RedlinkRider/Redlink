//! What MBF21's action functions take from their state.

/// Up to eight numbers that a patch gives a state for its action function. The
/// function has a value of its own for each one left out. Source: MBF21's
/// `Args1` to `Args8`.
///
/// ```
/// use redlink_definitions::StateArguments;
///
/// let mut arguments = StateArguments::default();
/// arguments.set(1, 0);
/// assert_eq!((arguments.get(0), arguments.get(1)), (None, Some(0)));
/// ```
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct StateArguments {
    values: [i32; Self::COUNT],
    /// One bit for each that the patch gives.
    given: u8,
}

impl StateArguments {
    /// How many there can be.
    pub const COUNT: usize = 8;

    /// The argument at `index`, from 0, if the patch gives it. See the
    /// [example](Self).
    #[must_use]
    pub fn get(&self, index: usize) -> Option<i32> {
        let value = *self.values.get(index)?;
        (self.given & (1 << index) != 0).then_some(value)
    }

    /// Gives the argument at `index`. Does nothing past the last. See the
    /// [example](Self).
    pub fn set(&mut self, index: usize, value: i32) {
        if let Some(old) = self.values.get_mut(index) {
            *old = value;
            self.given |= 1 << index;
        }
    }
}
