//! The skies that a WAD defines in its `SKYDEFS` lump. Follows the ID24
//! specification, version 0.99.2:
//! <https://github.com/doom-cross-port-collab/id24>.

use std::collections::BTreeMap;

use redlink_definitions::LumpName;
use serde_json::{Map, Value};
use tracing::warn;

use crate::json_lump::{JsonLump, JsonLumpError};
use crate::{Namespace, ResourceStore};

#[cfg(test)]
mod tests;

type Object = Map<String, Value>;

/// The flat that always shows the map's own sky.
const MAP_SKY_FLAT: &str = "F_SKY1";

/// How the skies of a WAD look, and the flats that show one.
///
/// ```
/// use redlink_resources::{LumpName, SkyDefinitions, SkyKind};
///
/// let lump = br#"{
///     "type": "skydefs", "version": "1.0.0", "metadata": {},
///     "data": {
///         "skies": [{
///             "type": 0, "name": "CLOUDS", "mid": 120,
///             "scrollx": 4, "scrolly": 0, "scalex": 1, "scaley": 1.25,
///             "fire": null, "foregroundtex": null
///         }],
///         "flatmapping": [{"flat": "F_CLOUDS", "sky": "CLOUDS"}]
///     }
/// }"#;
/// let skies = SkyDefinitions::read("clouds.wad", lump);
/// let clouds = LumpName::parse("CLOUDS")?;
/// assert_eq!(skies.flats[&LumpName::parse("F_CLOUDS")?], clouds);
/// let sky = skies.sky(clouds).ok_or("no such sky")?;
/// assert_eq!((sky.back.mid, &sky.kind), (120.0, &SkyKind::Plain));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SkyDefinitions {
    /// Every sky, in the order of the lump.
    pub skies: Vec<SkyDefinition>,
    /// The flats that show a sky, each with the texture of that sky.
    /// `F_SKY1` is never among them.
    pub flats: BTreeMap<LumpName, LumpName>,
}

/// How the sky with a certain texture looks. See the
/// [example](SkyDefinitions).
#[derive(Clone, Debug, PartialEq)]
pub struct SkyDefinition {
    /// The sky, or of two layers the one at the back. Its texture is what
    /// maps and flats name.
    pub back: SkyLayer,
    /// What else there is to it.
    pub kind: SkyKind,
}

/// The kinds of sky a WAD can define. See the [example](SkyDefinitions).
#[derive(Clone, Debug, PartialEq)]
pub enum SkyKind {
    /// A texture and nothing else.
    Plain,
    /// Fire, drawn in place of the texture.
    Fire(SkyFire),
    /// Another texture in front. Its color 0 shows what is behind it.
    Foreground(SkyLayer),
}

/// How a texture is laid on the sky. See the [example](SkyDefinitions).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyLayer {
    /// The name of the wall texture.
    pub texture: LumpName,
    /// The texture row on the horizon of a level view.
    pub mid: f32,
    /// Texels a second that the texture moves, across and down.
    pub scroll: [f32; 2],
    /// How wide and how tall a texel is, 1 as in Doom. Never 0.
    pub scale: [f32; 2],
}

/// Fire as in the PlayStation version of Doom. See the
/// [example](SkyDefinitions).
#[derive(Clone, Debug, PartialEq)]
pub struct SkyFire {
    /// Palette indices from cold to hot, at least one.
    pub palette: Vec<u8>,
    /// Seconds between two steps of the fire, more than 0.
    pub update_seconds: f32,
}

impl ResourceStore {
    /// The skies of the last mounted `SKYDEFS` lump. Without one, there are
    /// none. The first call after a mount logs what the lump gets wrong.
    ///
    /// ```
    /// use redlink_resources::{ResourceStore, SkyDefinitions};
    ///
    /// let store = ResourceStore::new();
    /// assert_eq!(store.sky_definitions(), &SkyDefinitions::default());
    /// ```
    #[must_use]
    pub fn sky_definitions(&self) -> &SkyDefinitions {
        self.sky_definitions.get_or_init(|| {
            LumpName::parse("SKYDEFS")
                .ok()
                .and_then(|name| self.find(Namespace::Global, name))
                .and_then(|lump| Some((lump, self.bytes(lump).ok()?)))
                .map(|(lump, bytes)| {
                    let source = self.mount_source(lump.mount());
                    SkyDefinitions::read(source.unwrap_or_default(), bytes)
                })
                .unwrap_or_default()
        })
    }
}

impl SkyDefinitions {
    /// Reads a lump that comes from `source`. Logs what it cannot use, with
    /// the line, and leaves that out. See the [example](Self).
    #[must_use]
    pub fn read(source: &str, lump: &[u8]) -> Self {
        match Self::parse(lump) {
            Ok((skies, problems)) => {
                for problem in problems {
                    warn!(source, "SKYDEFS: {problem}");
                }
                skies
            }
            Err(error) => {
                warn!(source, "ignoring a SKYDEFS lump: {error}");
                Self::default()
            }
        }
    }

    /// The definition of the sky with this texture; of several, the first.
    /// See the [example](Self).
    #[must_use]
    pub fn sky(&self, texture: LumpName) -> Option<&SkyDefinition> {
        self.skies.iter().find(|sky| sky.back.texture == texture)
    }

    /// The skies of a lump, and what is wrong with it.
    fn parse(lump: &[u8]) -> Result<(Self, Vec<String>), JsonLumpError> {
        let lump = JsonLump::read(lump, "skydefs", [1, 0, 0])?;
        let mut problems = Vec::new();
        let skies = items(&lump, "skies", &mut problems, sky);
        let flats = items(&lump, "flatmapping", &mut problems, flat_mapping);
        for key in lump.data.keys() {
            if !matches!(key.as_str(), "skies" | "flatmapping" | "comment") {
                let line = lump.line_of(key);
                problems.push(format!("line {line}: `{key}` is not supported"));
            }
        }
        Ok((Self { skies, flats: flats.into_iter().collect() }, problems))
    }
}

/// Reads every item of the list `key` that is sound.
fn items<T>(
    lump: &JsonLump,
    key: &str,
    problems: &mut Vec<String>,
    read: fn(&Object, &mut Vec<String>) -> Result<T, String>,
) -> Vec<T> {
    let list = match lump.data.get(key) {
        None | Some(Value::Null) => return Vec::new(),
        Some(Value::Array(list)) if !list.is_empty() => list,
        Some(_) => {
            let line = lump.line_of(key);
            problems.push(format!("line {line}: `{key}` needs a list"));
            return Vec::new();
        }
    };
    let mut sound = Vec::new();
    for (index, item) in list.iter().enumerate() {
        let mut notes = Vec::new();
        let item = item.as_object().ok_or_else(|| "needs fields".to_owned());
        match item.and_then(|item| read(item, &mut notes)) {
            Ok(item) => sound.push(item),
            Err(problem) => notes.push(format!("left out: {problem}")),
        }
        let line = lump.line_of_item(key, index);
        let notes = notes.into_iter();
        problems.extend(notes.map(|it| format!("line {line}: `{key}` {it}")));
    }
    sound
}

fn flat_mapping(
    item: &Object,
    _: &mut Vec<String>,
) -> Result<(LumpName, LumpName), String> {
    let flat = name(item, "flat")?;
    if flat.as_str() == MAP_SKY_FLAT {
        return Err(format!("`{MAP_SKY_FLAT}` always shows the map's sky"));
    }
    Ok((flat, name(item, "sky")?))
}

fn sky(
    item: &Object,
    notes: &mut Vec<String>,
) -> Result<SkyDefinition, String> {
    let given = |key: &str| item.get(key).filter(|value| !value.is_null());
    let part = |key: &str| {
        let part = given(key).and_then(Value::as_object);
        part.ok_or_else(|| format!("`{key}` is missing"))
    };
    let kind = match item.get("type").and_then(Value::as_u64) {
        Some(0) => SkyKind::Plain,
        Some(1) => SkyKind::Fire(fire(part("fire")?)?),
        Some(2) => SkyKind::Foreground(layer(part("foregroundtex")?)?),
        _ => return Err("`type` needs to be 0, 1 or 2".to_owned()),
    };
    let needless = [
        ("fire", !matches!(kind, SkyKind::Fire(_))),
        ("foregroundtex", !matches!(kind, SkyKind::Foreground(_))),
    ];
    for (key, needless) in needless {
        if needless && given(key).is_some() {
            notes.push(format!("`{key}` does not fit the `type`"));
        }
    }
    Ok(SkyDefinition { back: layer(item)?, kind })
}

fn layer(item: &Object) -> Result<SkyLayer, String> {
    let scale = |key| match number(item, key)? {
        0.0 => Err(format!("`{key}` cannot be 0")),
        scale => Ok(scale),
    };
    Ok(SkyLayer {
        texture: name(item, "name")?,
        mid: number(item, "mid")?,
        scroll: [number(item, "scrollx")?, number(item, "scrolly")?],
        scale: [scale("scalex")?, scale("scaley")?],
    })
}

fn fire(item: &Object) -> Result<SkyFire, String> {
    let index = |value: &Value| u8::try_from(value.as_u64()?).ok();
    let palette = item.get("palette").and_then(Value::as_array);
    let palette: Option<Vec<u8>> =
        palette.and_then(|list| list.iter().map(index).collect());
    let palette = palette
        .filter(|palette| !palette.is_empty())
        .ok_or("`palette` needs a list of numbers from 0 to 255")?;
    let update_seconds = number(item, "updatetime")?;
    if update_seconds <= 0.0 {
        return Err("`updatetime` needs to be more than 0".to_owned());
    }
    Ok(SkyFire { palette, update_seconds })
}

fn name(item: &Object, key: &str) -> Result<LumpName, String> {
    let name = item.get(key).and_then(Value::as_str);
    name.and_then(|name| LumpName::parse(name).ok())
        .ok_or_else(|| format!("`{key}` needs the name of a lump"))
}

fn number(item: &Object, key: &str) -> Result<f32, String> {
    let number = item.get(key).and_then(Value::as_f64);
    number
        .map(|number| number as f32)
        .filter(|number| number.is_finite())
        .ok_or_else(|| format!("`{key}` needs a number"))
}
