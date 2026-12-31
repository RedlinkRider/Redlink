//! The endings that a WAD defines in `finale` lumps. Follows the ID24
//! specification, version 0.99.2:
//! <https://github.com/doom-cross-port-collab/id24>, and the lumps of released
//! WADs where they differ.

use redlink_definitions::{
    BunnyScrollDefinition, CastEntry, CastFrame, FinaleDefinition, FinaleKind,
    LumpName, SoundId,
};
use serde_json::Value;
use tracing::warn;

use crate::json_lump::{
    JsonLump, JsonLumpError, Object, Step, name, number, tics,
};
use crate::translations::long_table_name;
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
        Some(2) => FinaleKind::CastCall(cast_call(
            lump,
            part("castrollcall")?,
            problems,
        )?),
        _ => return Err("`type` needs to be 0, 1 or 2".to_owned()),
    };
    let scrolls = matches!(kind, FinaleKind::BunnyScroll(_));
    let needless = [
        ("bunny", !scrolls),
        ("castrollcall", !matches!(kind, FinaleKind::CastCall(_))),
    ];
    for (key, needless) in needless {
        if needless && data.get(key).is_some_and(|it| !it.is_null()) {
            let line = lump.line_of(key);
            problems.push(format!("line {line}: `{key}` does not fit `type`"));
        }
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

/// Everyone in the cast call who is sound.
fn cast_call(
    lump: &JsonLump,
    item: &Object,
    problems: &mut Vec<String>,
) -> Result<Vec<CastEntry>, String> {
    // The specification calls the list `castmembers`, WADs `castanims`.
    let (key, list) = ["castanims", "castmembers"]
        .into_iter()
        .find_map(|key| Some((key, item.get(key)?.as_array()?)))
        .ok_or("`castrollcall` needs a list `castanims`")?;
    let mut cast = Vec::new();
    for (index, member) in list.iter().enumerate() {
        match cast_entry(member) {
            Ok(entry) => cast.push(entry),
            Err(problem) => {
                let line = lump.line_at(&[
                    Step::Key("castrollcall"),
                    Step::Key(key),
                    Step::Item(index),
                ]);
                problems.push(format!(
                    "line {line}: one of `{key}` is left out: {problem}"
                ));
            }
        }
    }
    if cast.is_empty() {
        return Err(format!("`{key}` has nobody to show"));
    }
    Ok(cast)
}

fn cast_entry(member: &Value) -> Result<CastEntry, String> {
    let member = member.as_object().ok_or("it needs fields")?;
    let frames = |key: &str| -> Result<Vec<CastFrame>, String> {
        let Some(list) = given(member, key) else { return Ok(Vec::new()) };
        let list = list.as_array();
        list.ok_or_else(|| format!("`{key}` needs a list"))?
            .iter()
            .map(cast_frame)
            .enumerate()
            .map(|(index, frame)| {
                frame
                    .map_err(|it| format!("`{key}` number {}: {it}", index + 1))
            })
            .collect()
    };
    let name = member.get("name").and_then(Value::as_str);
    let alive = frames("aliveframes")?;
    if alive.is_empty() {
        return Err("it has no `aliveframes`".to_owned());
    }
    Ok(CastEntry {
        name: name.ok_or("`name` needs a text")?.to_owned(),
        alert_sound: sound(member, "alertsound")?,
        alive,
        death: frames("deathframes")?,
    })
}

fn cast_frame(frame: &Value) -> Result<CastFrame, String> {
    let frame = frame.as_object().ok_or("it needs fields")?;
    let table = |key| match given(frame, key) {
        None => Ok(None),
        Some(value) if value.as_str() == Some("") => Ok(None),
        Some(_) => name(frame, key).map(Some),
    };
    Ok(CastFrame {
        picture: name(frame, "lump")?,
        mirrored: flag(frame, "flipped", false)?,
        tics: tics(number(frame, "duration")?),
        sound: sound(frame, "sound")?,
        translation: match given(frame, "translation")
            .and_then(Value::as_str)
            .and_then(long_table_name)
        {
            Some(name) => Some(name),
            None => table("translation")?,
        },
        transparency: table("tranmap")?,
    })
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
