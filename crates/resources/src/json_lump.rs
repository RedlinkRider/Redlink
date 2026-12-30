//! The frame that all JSON lumps of ID24 share: what kind of data a lump
//! holds, in which version, and the data itself. Follows the JSON lump
//! specification 0.9.2:
//! <https://github.com/doom-cross-port-collab/id24>.

use redlink_definitions::LumpName;
use serde_json::{Map, Value};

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
        let before = self.text.get(..self.place_of(key));
        1 + before.unwrap_or_default().matches('\n').count()
    }

    /// Where in the text `key` is first named within the data.
    fn place_of(&self, key: &str) -> usize {
        let start = self.text.find("\"data\"").unwrap_or_default();
        let name = format!("\"{key}\"");
        let place = self.text.get(start..).and_then(|it| it.find(&name));
        start + place.unwrap_or_default()
    }

    /// The line on which an item of the list `key` starts.
    pub(crate) fn line_of_item(&self, key: &str, index: usize) -> usize {
        let mut line = self.line_of(key);
        // The items are what stands one level deeper than the list's name.
        let (mut depth, mut commas, mut quoted) = (0, 0, false);
        let from_list = self.text.get(self.place_of(key)..);
        let mut escaped = false;
        for character in from_list.unwrap_or_default().chars() {
            let started = depth == 1 && commas == index;
            if started && !character.is_whitespace() {
                break;
            }
            match character {
                '\n' => line += 1,
                '"' if !escaped => quoted = !quoted,
                '[' | '{' if !quoted => depth += 1,
                ']' | '}' if !quoted => depth -= 1,
                ',' if !quoted && depth == 1 => commas += 1,
                _ => {}
            }
            escaped = quoted && character == '\\' && !escaped;
        }
        line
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
    use super::JsonLump;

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
