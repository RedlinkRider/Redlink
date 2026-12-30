//! Reads DeHackEd patches and applies them to the game's definitions.

use std::fmt;

use redlink_definitions::NameTable;

mod apply;
mod read;
mod standard;
#[cfg(test)]
mod tests;

/// What a DeHackEd patch says, in its own order.
///
/// Reading never fails. What cannot be understood is left out and listed in
/// [`problems`](Self::problems), so a mistake costs no more than its line.
///
/// ```
/// use redlink_resources::dehacked::{BlockKind, Patch};
///
/// let patch = Patch::read(
///     b"Patch File for DeHackEd v3.0\n\
///       Patch format = 6\n\
///       \n\
///       Thing 2 (Trooper)\n\
///       Hit points = 30\n\
///       Hit pionts\n",
/// );
/// let block = patch.blocks.first().ok_or("no block")?;
/// assert_eq!((block.line, &block.kind), (4, &BlockKind::Thing(2)));
/// let health = block.properties.first().ok_or("no property")?;
/// assert_eq!(health.name, "Hit points");
/// assert_eq!(health.number(), Some(30));
///
/// let problem = patch.problems.first().ok_or("no problem")?;
/// assert_eq!(problem.to_string(), "line 6: unknown text `Hit pionts`");
/// # Ok::<(), &'static str>(())
/// ```
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Patch {
    /// The blocks that could be read.
    pub blocks: Vec<Block>,
    /// The numbers it gives as `Doom version`; most patches have one, 19 or 21.
    pub versions: Vec<i32>,
    /// What was left out, and why.
    pub problems: Vec<Problem>,
}

/// One block: a heading, and the properties below it. See the
/// [example](Patch).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Block {
    /// The line of the heading; the first of a patch is 1.
    pub line: usize,
    /// What the block changes.
    pub kind: BlockKind,
    /// What it changes there; empty for [`BlockKind::Text`].
    pub properties: Vec<Property>,
}

/// What a block changes, from its heading. See the [example](Patch).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BlockKind {
    /// A thing by number; the first is 1.
    Thing(u32),
    /// A state by number, which DeHackEd calls a frame.
    Frame(u32),
    /// The action function of a state.
    Pointer {
        /// The state whose action changes: the number in parentheses. The one
        /// before it counts the states that have an action.
        frame: u32,
    },
    /// A weapon by number, from 0.
    Weapon(u32),
    /// A kind of ammunition by number, from 0.
    Ammo(u32),
    /// Starting health, armor limits and the like.
    Misc,
    /// A sound by number.
    Sound(u32),
    /// Where a sprite's name is in the original program.
    Sprite(u32),
    /// The letters of the cheats.
    Cheat,
    /// Action functions by name, for states by number: Boom's `[CODEPTR]`.
    ActionFunctions,
    /// Strings by their source names: Boom's `[STRINGS]`.
    Strings,
    /// The par times of maps: Boom's `[PARS]`. Their properties are called
    /// `par` and have two or three numbers.
    ParTimes,
    /// New names for sprites, sounds or songs, by number or by the old name:
    /// `[SPRITES]`, `[SOUNDS]` and `[MUSIC]`, which later ports added to
    /// Boom's sections.
    Names(NameTable),
    /// Another patch that applies here: Boom's `INCLUDE`.
    /// [`ResourceStore::mount_patch_path`] reads it; [`Patch::apply`] only
    /// reports it.
    ///
    /// [`ResourceStore::mount_patch_path`]: crate::ResourceStore::mount_patch_path
    Include {
        /// The file name as the patch has it.
        file: String,
        /// Whether to leave out its `Text` blocks, by the word `NOTEXT`.
        without_texts: bool,
    },
    /// A text of the original, and what replaces it.
    Text {
        /// The original's text.
        old: String,
        /// The text that replaces it.
        new: String,
    },
}

/// One line of a block, such as `Hit points = 30`. See the
/// [example](Patch).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Property {
    /// The line it is on; the first of a patch is 1.
    pub line: usize,
    /// What stands before the `=`.
    pub name: String,
    /// What stands after it.
    pub value: String,
}

impl Property {
    /// The number the value starts with; `None` if it starts with none, or
    /// with one that 32 bits cannot hold.
    ///
    /// Text after the number is ignored, as by the original's `sscanf`. A
    /// number may be hexadecimal (`0x1F`) or octal (`017`). Flags above
    /// `i32::MAX` keep their bits.
    ///
    /// ```
    /// use redlink_resources::dehacked::Property;
    ///
    /// let bits = |value: &str| {
    ///     Property { line: 1, name: "Bits".into(), value: value.into() }
    ///         .number()
    /// };
    /// assert_eq!(bits("-1"), Some(-1));
    /// assert_eq!(bits("0x10 solid"), Some(16));
    /// assert_eq!(bits("2147483648"), Some(i32::MIN));
    /// assert_eq!(bits("SOLID"), None);
    /// ```
    #[must_use]
    pub fn number(&self) -> Option<i32> {
        read::number(&self.value)
    }
}

/// Something in a patch that was left out. Displays with its line. See the
/// [example](Patch).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Problem {
    /// The line it is on; the first of a patch is 1.
    pub line: usize,
    /// What is wrong.
    pub kind: ProblemKind,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.kind)
    }
}

/// Why something in a patch was left out. See the [example](Patch).
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[non_exhaustive]
pub enum ProblemKind {
    /// The line is neither a heading nor a property.
    #[error("unknown text `{0}`")]
    UnknownText(String),
    /// A property stands before the first heading, or after a `Text` block.
    #[error("`{0}` belongs to no block")]
    OutsideBlock(String),
    /// The section, block or property is one Redlink does not know yet.
    #[error("`{0}` is not supported yet")]
    Unsupported(String),
    /// A `Pointer` heading does not say which state it is for.
    #[error("the pointer names no frame, as in `Pointer 1 (Frame 2)`")]
    PointerWithoutFrame,
    /// The patch ends before a `Text` block has all its letters.
    #[error("the text is {missing} bytes shorter than its heading says")]
    TextTooShort {
        /// How many bytes are missing.
        missing: usize,
    },
    /// The property needs a number.
    #[error("`{0}` is not a number")]
    NotANumber(String),
    /// The name is too long for a lump, or no four letters for a sprite.
    #[error("`{0}` cannot be the name of a lump of this kind")]
    NotAName(String),
    /// A patch includes another, but is in a WAD or not from a file.
    #[error("`{0}` is left out, as only patch files can include others")]
    IncludeOutsideFile(String),
    /// A file that a patch includes cannot be read.
    #[error("cannot include `{file}`: {reason}")]
    Include {
        /// The file name as the patch has it.
        file: String,
        /// What is wrong with it.
        reason: String,
    },
    /// Strings that the original lacks and Redlink does not show.
    #[error("there are no strings {}", .0.join(", "))]
    UnknownStrings(Vec<String>),
    /// The property needs an episode, a map and seconds, or the last two.
    #[error("`{0}` is no par time, as in `par 1 30` or `par 1 1 30`")]
    NotAParTime(String),
    /// It came after the standard the WAD says it is made for. Source: the
    /// `COMPLVL` lump.
    #[error("{0} is newer than the WAD's compatibility level")]
    TooNew(String),
    /// No weapon or several are in hand at the start of a game. Source: the
    /// ID24 specification.
    #[error("the player must start with exactly one weapon in hand")]
    StartingWeapon,
    /// The state's action function takes fewer arguments. Source: the MBF21
    /// specification, which has the game stop then.
    #[error("the action function of this frame takes no `{0}`")]
    SurplusArgument(String),
    /// The game has no room for another of these.
    #[error("there are too many {0}")]
    TooMany(&'static str),
    /// The game's tables have nothing with this number.
    #[error("there is no {0}")]
    Missing(String),
    /// The patch is in a format other than 6, the only one with this syntax.
    #[error("patch format {0} is not supported; reading it as format 6")]
    PatchFormat(String),
}
