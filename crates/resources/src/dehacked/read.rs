//! The lines of a patch, and what each of them starts or says.

use redlink_definitions::NameTable;

use super::{Block, BlockKind, Patch, Problem, ProblemKind, Property};

/// Lines that say something about the patch itself, or only to other
/// programs. Two are WhackEd's. `Valid hashes`, of ID24, lists the patches this
/// one was tested with, but by its specification none can match yet.
const PREAMBLE: [&str; 5] =
    ["Patch File", "Doom version", "Engine config", "IWAD", "Valid hashes"];

impl Patch {
    /// Reads the text of a patch. See the [example](Self).
    #[must_use]
    pub fn read(text: &[u8]) -> Self {
        // The lengths of `Text` blocks count a line's end as one byte.
        let text: Vec<u8> =
            text.iter().copied().filter(|&byte| byte != b'\r').collect();
        let mut reader = Reader {
            rest: &text,
            line: 0,
            place: Place::Outside,
            patch: Self::default(),
        };
        while let Some(line) = reader.next_line() {
            reader.read_line(&line);
        }
        reader.patch
    }
}

/// Where the line being read stands.
#[derive(Clone, Copy, Eq, PartialEq)]
enum Place {
    /// Before the first heading, or after a `Text` block.
    Outside,
    /// In the last block of the patch.
    Block,
    /// In a section or block that is left out as a whole.
    LeftOut,
}

struct Reader<'a> {
    /// What follows the current line.
    rest: &'a [u8],
    /// The number of the current line, from 1.
    line: usize,
    place: Place,
    patch: Patch,
}

impl Reader<'_> {
    fn next_line(&mut self) -> Option<String> {
        if self.rest.is_empty() {
            return None;
        }
        let end = self.rest.iter().position(|&byte| byte == b'\n');
        let line = self.take(end.unwrap_or(self.rest.len()));
        self.rest = self.rest.get(1..).unwrap_or_default();
        self.line += 1;
        Some(line)
    }

    /// The next `length` bytes, or what is left.
    fn take(&mut self, length: usize) -> String {
        let (taken, rest) =
            self.rest.split_at_checked(length).unwrap_or((self.rest, &[]));
        self.rest = rest;
        String::from_utf8_lossy(taken).into_owned()
    }

    fn read_line(&mut self, line: &str) {
        let line = line
            .trim_matches(|it: char| it == '\0' || it.is_ascii_whitespace());
        if line.is_empty() || line.starts_with('#') {
            return;
        }
        if let Some(file) = included(line) {
            self.read_include(file);
        } else if let Some(section) = section(line) {
            self.start_section(section);
        } else if let Some(heading) = Heading::read(line) {
            self.start_block(&heading);
        } else if self.place != Place::LeftOut {
            self.read_property(line);
        }
    }

    /// `INCLUDE NOTEXT other.deh`, whose second word may be missing.
    fn read_include(&mut self, rest: &str) {
        let mut file = rest;
        let first = rest.split_once(|it: char| it.is_ascii_whitespace());
        let without_texts = match first {
            Some((word, name)) if word.eq_ignore_ascii_case("NOTEXT") => {
                file = name.trim_start();
                true
            }
            _ => false,
        };
        let kind = BlockKind::Include { file: file.to_owned(), without_texts };
        self.place = Place::Outside;
        let line = self.line;
        self.patch.blocks.push(Block { line, kind, properties: Vec::new() });
    }

    fn start_section(&mut self, section: &str) {
        let kind = match section.to_ascii_uppercase().as_str() {
            "[CODEPTR]" => BlockKind::ActionFunctions,
            "[STRINGS]" => BlockKind::Strings,
            "[PARS]" => BlockKind::ParTimes,
            "[SPRITES]" => BlockKind::Names(NameTable::Sprites),
            "[SOUNDS]" => BlockKind::Names(NameTable::Sounds),
            "[MUSIC]" => BlockKind::Names(NameTable::Songs),
            _ => {
                self.problem(ProblemKind::Unsupported(section.to_owned()));
                self.place = Place::LeftOut;
                return;
            }
        };
        self.place = Place::Block;
        let line = self.line;
        self.patch.blocks.push(Block { line, kind, properties: Vec::new() });
    }

    fn start_block(&mut self, heading: &Heading<'_>) {
        let line = self.line;
        let number = heading.number;
        let kind = match heading.word.to_ascii_lowercase().as_str() {
            "thing" => BlockKind::Thing(number),
            "frame" => BlockKind::Frame(number),
            "pointer" => match frame_in_parentheses(heading.rest) {
                Some(frame) => BlockKind::Pointer { frame },
                None => {
                    self.problem(ProblemKind::PointerWithoutFrame);
                    self.place = Place::LeftOut;
                    return;
                }
            },
            "weapon" => BlockKind::Weapon(number),
            "ammo" => BlockKind::Ammo(number),
            "misc" => BlockKind::Misc,
            "sound" => BlockKind::Sound(number),
            "sprite" => BlockKind::Sprite(number),
            "cheat" => BlockKind::Cheat,
            _ => match self.read_text(number, heading.rest) {
                Some(text) => text,
                None => return,
            },
        };
        self.place = match kind {
            BlockKind::Text { .. } => Place::Outside,
            _ => Place::Block,
        };
        self.patch.blocks.push(Block { line, kind, properties: Vec::new() });
    }

    /// The two texts below a `Text` heading, which gives their lengths. They
    /// follow each other without anything in between.
    fn read_text(&mut self, old: u32, rest: &str) -> Option<BlockKind> {
        self.place = Place::Outside;
        let old = usize::try_from(old).ok()?;
        let new = rest.split_whitespace().next().and_then(|it| it.parse().ok());
        let Some(new) = new else {
            self.problem(ProblemKind::UnknownText(format!("Text {old}")));
            return None;
        };
        let missing = old.saturating_add(new).saturating_sub(self.rest.len());
        if missing > 0 {
            self.problem(ProblemKind::TextTooShort { missing });
            // The numbers may be wrong, so the blocks below are still read.
            self.place = Place::LeftOut;
            return None;
        }
        let texts = self.rest.get(..old + new).unwrap_or_default();
        self.line += texts.iter().filter(|&&byte| byte == b'\n').count();
        let kind = BlockKind::Text { old: self.take(old), new: self.take(new) };
        // The end of the last line, which has been counted as the heading's.
        if let Some(rest) = self.rest.strip_prefix(b"\n") {
            self.rest = rest;
            self.line += 1;
        }
        Some(kind)
    }

    /// The kind of the block that the current line is in.
    fn block_kind(&self) -> Option<&BlockKind> {
        let block = self.patch.blocks.last();
        block.filter(|_| self.place == Place::Block).map(|block| &block.kind)
    }

    /// The whole string that starts with `value`. A backslash at the end of
    /// a line continues it on the next, without the spaces that start it.
    fn read_string(&mut self, value: &str) -> String {
        let mut text = value.to_owned();
        while text.ends_with('\\') {
            text.pop();
            let Some(next) = self.next_line() else { break };
            text.push_str(next.trim());
        }
        text.replace("\\n", "\n")
    }

    fn read_property(&mut self, line: &str) {
        let first_line = self.line;
        let pair = match self.block_kind() {
            // `par 1 30`: the only property without `=`.
            Some(BlockKind::ParTimes) => {
                line.split_once(|it: char| it.is_ascii_whitespace())
            }
            _ => line.split_once('='),
        };
        let Some((name, value)) = pair else {
            if !is_preamble(line) {
                self.problem(ProblemKind::UnknownText(line.to_owned()));
            }
            return;
        };
        let (name, mut value) = (name.trim(), value.trim());
        let string;
        if self.block_kind() == Some(&BlockKind::Strings) {
            string = self.read_string(value);
            value = &string;
        }
        if name.eq_ignore_ascii_case("Doom version") {
            self.patch.versions.extend(number(value));
        }
        let block = match self.place {
            Place::Block => self.patch.blocks.last_mut(),
            Place::Outside | Place::LeftOut => None,
        };
        if let Some(block) = block {
            block.properties.push(Property {
                line: first_line,
                name: name.to_owned(),
                value: value.to_owned(),
            });
        } else if name.eq_ignore_ascii_case("Patch format") {
            if value != "6" {
                self.problem(ProblemKind::PatchFormat(value.to_owned()));
            }
        } else if !is_preamble(line) {
            self.problem(ProblemKind::OutsideBlock(line.to_owned()));
        }
    }

    fn problem(&mut self, kind: ProblemKind) {
        self.patch.problems.push(Problem { line: self.line, kind });
    }
}

/// The first line of a block, such as `Thing 2 (Trooper)`.
struct Heading<'a> {
    word: &'a str,
    number: u32,
    rest: &'a str,
}

impl<'a> Heading<'a> {
    /// `None` for any other line, such as `Sprite number = 5`, or `Frame 5 =
    /// Look` in a `[CODEPTR]` section.
    fn read(line: &'a str) -> Option<Self> {
        const WORDS: [&str; 10] = [
            "Thing", "Frame", "Pointer", "Weapon", "Ammo", "Misc", "Sound",
            "Sprite", "Cheat", "Text",
        ];
        let (word, rest) =
            line.split_once(|it: char| it.is_ascii_whitespace())?;
        if !WORDS.iter().any(|it| it.eq_ignore_ascii_case(word)) {
            return None;
        }
        let rest = rest.trim_start();
        let digits = rest.strip_prefix('-').unwrap_or(rest);
        let sign = rest.len() - digits.len();
        // The number of a `Text` is a length.
        if sign > 0 && word.eq_ignore_ascii_case("Text") {
            return None;
        }
        let end = digits
            .find(|it: char| !it.is_ascii_digit())
            .unwrap_or(digits.len());
        let (number, rest) = rest.split_at_checked(sign + end)?;
        let rest = rest.trim_start();
        let number = row_number(number).filter(|_| !rest.starts_with('='))?;
        Some(Self { word, number, rest })
    }
}

/// What follows Boom's `INCLUDE` on its line.
fn included(line: &str) -> Option<&str> {
    let (word, rest) = line.split_once(|it: char| it.is_ascii_whitespace())?;
    word.eq_ignore_ascii_case("INCLUDE").then(|| rest.trim_start())
}

/// The heading of a section that Boom or a later port added.
fn section(line: &str) -> Option<&str> {
    let first = line.split_ascii_whitespace().next()?;
    (first.starts_with('[') && first.ends_with(']')).then_some(first)
}

/// The number in `(Frame 2)`.
fn frame_in_parentheses(text: &str) -> Option<u32> {
    let (_, number) = text
        .strip_prefix('(')?
        .split_once(|it: char| it.is_ascii_whitespace())?;
    row_number(number.trim_start().split_once(')')?.0.trim_end())
}

/// The number of a row in a table. ID24 writes those of its own rows, from
/// 0x9000_0000 on, as negative ones.
pub(super) fn row_number(text: &str) -> Option<u32> {
    let negative = || text.parse().ok().map(i32::cast_unsigned);
    text.parse().ok().or_else(negative)
}

fn is_preamble(line: &str) -> bool {
    PREAMBLE.iter().any(|start| {
        line.get(..start.len()).is_some_and(|it| it.eq_ignore_ascii_case(start))
    })
}

/// See [`Property::number`].
pub(super) fn number(text: &str) -> Option<i32> {
    let text = text.trim_start();
    let (negative, digits) = match text.strip_prefix('-') {
        Some(digits) => (true, digits),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let hexadecimal =
        digits.strip_prefix("0x").or_else(|| digits.strip_prefix("0X"));
    let value = match hexadecimal {
        Some(digits) => leading(digits, 16)?,
        // `08` is no octal number, so it is 8.
        None if digits.starts_with('0')
            && digit_count(digits, 8) == digit_count(digits, 10) =>
        {
            leading(digits, 8)?
        }
        None => leading(digits, 10)?,
    };
    let value = if negative { -value } else { value };
    i32::try_from(value)
        .ok()
        .or_else(|| u32::try_from(value).ok().map(u32::cast_signed))
}

fn digit_count(text: &str, radix: u32) -> usize {
    text.chars().take_while(|it| it.is_digit(radix)).count()
}

/// The number that the digits at the start of `text` make.
fn leading(text: &str, radix: u32) -> Option<i64> {
    let digits = text.get(..digit_count(text, radix))?;
    i64::from_str_radix(digits, radix).ok()
}
