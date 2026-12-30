//! The endings that a WAD defines in `finale` lumps. Follows the ID24
//! specification, version 0.99.2:
//! <https://github.com/doom-cross-port-collab/id24>, and the lumps of released
//! WADs where they differ.

use redlink_definitions::{
    BunnyScrollDefinition, FinaleDefinition, FinaleKind, LumpName, SoundId,
};
use serde_json::Value;
use tracing::warn;

use crate::json_lump::{JsonLump, JsonLumpError, Object, name};
use crate::{Namespace, ResourceStore};

#[cfg(test)]
mod tests;

/// The most pictures that can close the bunny's page.
const MOST_CLOSING_PICTURES: u64 = 100;

impl ResourceStore {
    /// The ending that the lump `name` defines. `None` if there is no such
    /// lump or it is malformed. Logs what the lump gets wrong.
    ///
    /// ```
    /// use redlink_resources::{LumpName, ResourceStore};
    ///
    /// let store = ResourceStore::new();
    /// assert_eq!(store.finale(LumpName::parse("DFINALE")?), None);
    /// # Ok::<(), redlink_resources::LumpNameError>(())
    /// ```
    #[must_use]
    pub fn finale(&self, name: LumpName) -> Option<FinaleDefinition> {
        let Some(id) = self.find(Namespace::Global, name) else {
            warn!("there is no ending {name}");
            return None;
        };
        let source = self.mount_source(id.mount()).unwrap_or_default();
        let (finale, problems) = match read(self.bytes(id).ok()?) {
            Ok(read) => read,
            Err(error) => {
                warn!(source, "ignoring the ending {name}: {error}");
                return None;
            }
        };
        for problem in problems {
            warn!(source, "{name}: {problem}");
        }
        finale
    }
}

/// The ending of a lump if that is sound, and what is wrong with it.
fn read(
    lump: &[u8],
) -> Result<(Option<FinaleDefinition>, Vec<String>), JsonLumpError> {
    let lump = JsonLump::read(lump, "finale", [1, 0, 0])?;
    let mut problems = Vec::new();
    for key in lump.data.keys() {
        let known = matches!(
            key.as_str(),
            "type"
                | "music"
                | "musicloops"
                | "background"
                | "donextmap"
                | "bunny"
                | "castrollcall"
                | "comment"
        );
        if !known {
            let line = lump.line_of(key);
            problems.push(format!("line {line}: `{key}` is not supported"));
        }
    }
    let finale = finale(&lump, &mut problems);
    let finale = finale.map_err(|problem| {
        problems.push(format!("the ending is left out: {problem}"));
    });
    Ok((finale.ok(), problems))
}

fn finale(
    lump: &JsonLump,
    problems: &mut Vec<String>,
) -> Result<FinaleDefinition, String> {
    let data = &lump.data;
    let part = |key: &str| {
        let part = data.get(key).and_then(Value::as_object);
        part.ok_or_else(|| format!("`{key}` is missing"))
    };
    let kind = match data.get("type").and_then(Value::as_u64) {
        Some(0) => FinaleKind::Picture,
        Some(1) => FinaleKind::BunnyScroll(bunny_scroll(part("bunny")?)?),
        _ => return Err("`type` needs to be 0 or 1".to_owned()),
    };
    let scrolls = matches!(kind, FinaleKind::BunnyScroll(_));
    if !scrolls && data.get("bunny").is_some_and(|it| !it.is_null()) {
        let line = lump.line_of("bunny");
        problems.push(format!("line {line}: `bunny` does not fit `type`"));
    }
    Ok(FinaleDefinition {
        background: name(data, "background")?,
        music: name(data, "music")?,
        // The specification has no such field; only the bunny's song ends.
        music_loops: flag(data, "musicloops", !scrolls)?,
        goes_on: flag(data, "donextmap", false)?,
        kind,
    })
}

fn bunny_scroll(item: &Object) -> Result<BunnyScrollDefinition, String> {
    let count = item.get("overlaycount").and_then(Value::as_u64);
    let closing_pictures = match given(item, "overlay") {
        None => Vec::new(),
        Some(pattern) => (0..count.unwrap_or(1).min(MOST_CLOSING_PICTURES))
            .map(|number| numbered(pattern.as_str()?, number))
            .collect::<Option<_>>()
            .ok_or("`overlay` needs the name of a lump, such as `END%i`")?,
    };
    let place = |key| match given(item, key) {
        None => Ok(0),
        Some(value) => value
            .as_i64()
            .and_then(|it| i32::try_from(it).ok())
            .ok_or_else(|| format!("`{key}` needs a whole number")),
    };
    Ok(BunnyScrollDefinition {
        other_picture: name(item, "stitchimage")?,
        closing_pictures,
        sound: sound(item, "overlaysound")?,
        position: [place("overlayx")?, place("overlayy")?],
    })
}

/// The lump that `pattern` names for a number, which C would print into it.
fn numbered(pattern: &str, number: u64) -> Option<LumpName> {
    let number = number.to_string();
    let name = pattern.replace("%i", &number).replace("%d", &number);
    LumpName::parse(&name).ok()
}

fn given<'a>(item: &'a Object, key: &str) -> Option<&'a Value> {
    item.get(key).filter(|value| !value.is_null())
}

fn flag(item: &Object, key: &str, unsaid: bool) -> Result<bool, String> {
    given(item, key).map_or(Ok(unsaid), |value| {
        value
            .as_bool()
            .ok_or_else(|| format!("`{key}` needs to be true or false"))
    })
}

/// A sound by its DeHackEd number; 0 is none.
fn sound(item: &Object, key: &str) -> Result<Option<SoundId>, String> {
    let Some(value) = given(item, key) else { return Ok(None) };
    let number = value.as_u64().and_then(|it| u32::try_from(it).ok());
    let number =
        number.ok_or_else(|| format!("`{key}` needs the number of a sound"))?;
    Ok((number > 0).then_some(SoundId(number)))
}
