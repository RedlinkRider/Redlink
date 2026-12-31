//! The frame that all JSON lumps of ID24 share: what kind of data a lump
//! holds, in which version, and the data itself. Follows the JSON lump
//! specification 0.9.2:
//! <https://github.com/doom-cross-port-collab/id24>.

use redlink_definitions::LumpName;
use serde_json::{Map, Value};

pub(crate) use reader::{Reader, flag, integer, optional_name};

mod reader;

const TICS_PER_SECOND: f32 = 35.0;

/// The fields of an item in a lump.
pub(crate) type Object = Map<String, Value>;

/// A lump whose frame is sound, with its data not yet looked at.
#[derive(Debug)]
pub(crate) struct JsonLump {
    pub(crate) data: Object,
    text: String,
}

/// Why nothing in a JSON lump can be used.
#[derive(Debug, thiserror::Error)]
pub(crate) enum JsonLumpError {
    #[error("it is not valid JSON: {0}")]
    Syntax(#[from] serde_json::Error),
    #[error("its `type` is not `{0}`")]
    OtherType(&'static str),
    #[error("Redlink cannot read version {0}")]
    Version(String),
    #[error("it has no `data`")]
    NoData,
}

impl JsonLump {
    /// Reads a lump of the given `type`, up to the version `newest`.
    pub(crate) fn read(
        bytes: &[u8],
        kind: &'static str,
        newest: [u32; 3],
    ) -> Result<Self, JsonLumpError> {
        let text = String::from_utf8_lossy(bytes);
        let text = text.trim_start_matches('\u{feff}').trim_end_matches('\0');
        let mut root: Value = serde_json::from_str(text)?;
        if root.get("type").and_then(Value::as_str) != Some(kind) {
            return Err(JsonLumpError::OtherType(kind));
        }
        let version = root.get("version").and_then(Value::as_str);
        let version = version.unwrap_or_default();
        if parse_version(version).is_none_or(|it| it > newest) {
            return Err(JsonLumpError::Version(format!("`{version}`")));
        }
        let data = root.get_mut("data").map(Value::take);
        let Some(Value::Object(data)) = data else {
            return Err(JsonLumpError::NoData);
        };
        Ok(Self { data, text: text.to_owned() })
    }

    /// The line on which `key` is first named; the first line is 1. Values
    /// do not remember where they stood, so this looks for the name.
    pub(crate) fn line_of(&self, key: &str) -> usize {
        let start = self.text.find("\"data\"").unwrap_or_default();
        let name = format!("\"{key}\"");
        let place = self.text.get(start..).and_then(|it| it.find(&name));
        let before = self.text.get(..start + place.unwrap_or_default());
        1 + before.unwrap_or_default().matches('\n').count()
    }

    /// The line on which an item of the list `key` starts.
    pub(crate) fn line_of_item(&self, key: &str, index: usize) -> usize {
        self.line_at(&[Step::Key(key), Step::Item(index)])
    }

    /// The line on which a value starts, found by the steps that lead to it
    /// from the data. If a step leads nowhere, the line of the one before.
    pub(crate) fn line_at(&self, steps: &[Step<'_>]) -> usize {
        let mut scanner = Scanner { text: self.text.as_bytes(), place: 0 };
        for step in [Step::Key("data")].iter().chain(steps) {
            let before = scanner.place;
            if !scanner.take(*step) {
                scanner.place = before;
                break;
            }
        }
        let before = self.text.get(..scanner.place).unwrap_or_default();
        1 + before.matches('\n').count()
    }
}

/// How to get from a value to one within it.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Step<'a> {
    Key(&'a str),
    Item(usize),
}

/// A place in a text that is known to be valid JSON.
struct Scanner<'a> {
    text: &'a [u8],
    place: usize,
}

impl Scanner<'_> {
    /// The next character that is no white space, which it stands on then.
    fn next(&mut self) -> Option<u8> {
        let rest = self.text.get(self.place..)?;
        self.place += rest.iter().position(|it| !it.is_ascii_whitespace())?;
        self.text.get(self.place).copied()
    }

    /// Goes from the start of a value to the start of one within it.
    fn take(&mut self, step: Step<'_>) -> bool {
        let opening = if matches!(step, Step::Key(_)) { b'{' } else { b'[' };
        if self.next() != Some(opening) {
            return false;
        }
        self.place += 1;
        let mut index = 0;
        while !matches!(self.next(), None | Some(b'}' | b']')) {
            let found = match step {
                Step::Key(key) => {
                    let start = self.place + 1;
                    let end = start + key.len();
                    let named = self.text.get(start..end)
                        == Some(key.as_bytes())
                        && self.text.get(end) == Some(&b'"');
                    self.skip_name();
                    named
                }
                Step::Item(item) => item == index,
            };
            self.next();
            if found {
                return true;
            }
            self.skip_value();
            if self.next() == Some(b',') {
                self.place += 1;
            }
            index += 1;
        }
        false
    }

    /// Goes from the name of a field to behind the colon.
    fn skip_name(&mut self) {
        self.skip_text();
        self.next();
        self.place += 1;
    }

    /// Goes from an opening quotation mark to behind the closing one.
    fn skip_text(&mut self) {
        self.place += 1;
        while let Some(character) = self.text.get(self.place) {
            self.place += if *character == b'\\' { 2 } else { 1 };
            if *character == b'"' {
                break;
            }
        }
    }

    fn skip_value(&mut self) {
        let mut depth = 0;
        while let Some(character) = self.text.get(self.place) {
            match character {
                b'"' => {
                    self.skip_text();
                    continue;
                }
                b'[' | b'{' => depth += 1,
                b',' | b']' | b'}' if depth == 0 => break,
                b']' | b'}' => depth -= 1,
                _ => {}
            }
            self.place += 1;
        }
    }
}

/// The three numbers of a version such as `1.0.0`.
fn parse_version(text: &str) -> Option<[u32; 3]> {
    let mut numbers = text.split('.').map(|it| it.parse().ok());
    let version = [numbers.next()??, numbers.next()??, numbers.next()??];
    numbers.next().is_none().then_some(version)
}

/// The lump that the field `key` names.
pub(crate) fn name(item: &Object, key: &str) -> Result<LumpName, String> {
    let name = item.get(key).and_then(Value::as_str);
    name.and_then(|name| LumpName::parse(name).ok())
        .ok_or_else(|| format!("`{key}` needs the name of a lump"))
}

/// Seconds as tics, at least one.
pub(crate) fn tics(seconds: f32) -> u32 {
    ((seconds * TICS_PER_SECOND).round() as u32).max(1)
}

/// The number in the field `key`.
pub(crate) fn number(item: &Object, key: &str) -> Result<f32, String> {
    let number = item.get(key).and_then(Value::as_f64);
    number
        .map(|number| number as f32)
        .filter(|number| number.is_finite())
        .ok_or_else(|| format!("`{key}` needs a number"))
}

#[cfg(test)]
mod tests {
    use super::{JsonLump, Step::Item, Step::Key};

    fn read(text: &str) -> Result<JsonLump, String> {
        JsonLump::read(text.as_bytes(), "test", [1, 2, 0])
            .map_err(|error| error.to_string())
    }

    #[test]
    fn a_sound_frame_gives_its_data_and_the_lines_of_its_keys() {
        let lump = read(
            "\u{feff}{\"type\": \"test\", \"version\": \"1.1.9\",\n\
             \"metadata\": {\"b\": 0},\n\"data\": {\"a\": 1,\n\"b\": 2}}\n\0",
        )
        .unwrap();
        assert_eq!(lump.data["b"], 2);
        assert_eq!((lump.line_of("a"), lump.line_of("b")), (3, 4));
    }

    #[test]
    fn the_items_of_a_list_have_lines_of_their_own() {
        let lump = read(
            "{\"type\": \"test\", \"version\": \"1.0.0\", \"data\": {\n\
             \"list\": [\n{\"a\": [1, 2]},\n\n{\"b\": \"],\\\"[\",\n\
             \"c\": 0}, 7,\n8]}}",
        )
        .unwrap();
        let lines = [0, 1, 2, 3].map(|item| lump.line_of_item("list", item));
        assert_eq!(lines, [3, 5, 6, 7]);
        // The list may start on the line of what is around it.
        let lump = read(
            "{\"type\": \"test\", \"version\": \"1.0.0\",\n\
             \"data\": {\"other\": [0, 1], \"list\": [\n1,\n2]}}",
        )
        .unwrap();
        let lines = [0, 1].map(|item| lump.line_of_item("list", item));
        assert_eq!(lines, [3, 4]);
    }

    #[test]
    fn values_deep_within_others_have_lines_of_their_own() {
        let lump = read(
            "{\"type\": \"test\", \"version\": \"1.0.0\", \"data\": {\n\
             \"bars\": [{\"parts\": []}, {\"name\": \"a\\\"parts\",\n\
             \"parts\": [\n{\"x\": -1.5}, null,\n{\"parts\": [\n7]}]}]}}",
        )
        .unwrap();
        let parts = Key("parts");
        for (steps, line) in [
            (&[Key("bars"), Item(0), parts] as &[_], 2),
            (&[Key("bars"), Item(1), parts], 3),
            (&[Key("bars"), Item(1), parts, Item(0), Key("x")], 4),
            (&[Key("bars"), Item(1), parts, Item(2), parts, Item(0)], 6),
            // What is not there has the line of what is around it.
            (&[Key("bars"), Item(1), parts, Item(2), Key("x")], 5),
            (&[Key("bars"), Item(9), parts], 2),
            (&[], 1),
        ] {
            assert_eq!(lump.line_at(steps), line, "{steps:?}");
        }
    }

    #[test]
    fn a_broken_frame_says_what_is_wrong() {
        let frame = |kind: &str, version: &str, data: &str| {
            format!(
                r#"{{"type": {kind}, "version": {version}, "data": {data}}}"#
            )
        };
        let good = (r#""test""#, r#""1.0.0""#, "{}");
        for (text, expected) in [
            (frame(r#""other""#, good.1, good.2), "its `type` is not `test`"),
            (frame("7", good.1, good.2), "its `type` is not `test`"),
            (
                frame(good.0, r#""1.2.1""#, good.2),
                "Redlink cannot read version `1.2.1`",
            ),
            (
                frame(good.0, r#""1.0""#, good.2),
                "Redlink cannot read version `1.0`",
            ),
            (frame(good.0, good.1, "null"), "it has no `data`"),
            ("[]".to_owned(), "its `type` is not `test`"),
        ] {
            assert_eq!(read(&text).unwrap_err(), expected, "{text}");
        }
        let error = read("{\n\"type\": \"test\",\n}").unwrap_err();
        assert!(error.starts_with("it is not valid JSON"), "{error}");
        assert!(error.contains("line 3"), "{error}");
    }
}
