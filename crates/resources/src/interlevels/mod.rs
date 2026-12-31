//! The animated pages between maps that a WAD defines in `interlevel` lumps.
//! Follows the ID24 specification, version 0.99.2:
//! <https://github.com/doom-cross-port-collab/id24>.

use std::collections::BTreeSet;

use redlink_definitions::{
    InterlevelAnimation, InterlevelCondition, InterlevelDefinition,
    InterlevelDuration, InterlevelFrame, InterlevelLayer, LumpName,
};
use serde_json::Value;
use tracing::warn;

use crate::json_lump::{
    JsonLump, JsonLumpError, Object, Reader, integer, name, number, tics,
};
use crate::{Namespace, ResourceStore};

#[cfg(test)]
mod tests;

/// The bits of a frame's `type`.
const ENDLESS: i32 = 1;
const FIXED: i32 = 2;
const RANDOM: i32 = 4;
const RANDOM_START: i32 = 0x1000;

impl ResourceStore {
    /// The page between maps in the lump `name`, if the entry of a map names
    /// it as its `exitanim` or `enteranim`. `None` if there is no such lump
    /// or it cannot be used. The first call after a mount reads all of them
    /// and logs what they get wrong.
    ///
    /// ```
    /// use redlink_resources::{LumpName, ResourceStore};
    ///
    /// let store = ResourceStore::new();
    /// assert_eq!(store.interlevel(LumpName::parse("CASTLE")?), None);
    /// # Ok::<(), redlink_resources::LumpNameError>(())
    /// ```
    #[must_use]
    pub fn interlevel(&self, name: LumpName) -> Option<&InterlevelDefinition> {
        let read = || {
            let lumps = self.map_entry_lumps();
            let entries = lumps.iter().flat_map(|(_, it)| &it.entries);
            let names: BTreeSet<_> = entries
                .flat_map(|(_, it)| [it.exit_animation, it.enter_animation])
                .flatten()
                .collect();
            let pages = names.into_iter();
            pages
                .filter_map(|it| Some((it, self.read_interlevel(it)?)))
                .collect()
        };
        self.interlevels.get_or_init(read).get(&name)
    }

    fn read_interlevel(&self, name: LumpName) -> Option<InterlevelDefinition> {
        let Some(id) = self.find(Namespace::Global, name) else {
            warn!("there is no page {name} for between maps");
            return None;
        };
        let source = self.mount_source(id.mount()).unwrap_or_default();
        let has_picture = |picture| {
            [Namespace::Global, Namespace::Sprites]
                .into_iter()
                .any(|space| self.find(space, picture).is_some())
        };
        let (page, problems) = match read(self.bytes(id).ok()?, &has_picture) {
            Ok(read) => read,
            Err(error) => {
                warn!(source, "ignoring the page {name}: {error}");
                return None;
            }
        };
        for problem in problems {
            warn!(source, "{name}: {problem}");
        }
        if let Some(page) = &page
            && self.find(Namespace::Global, page.music).is_none()
        {
            warn!(source, "{name}: there is no song {}", page.music);
        }
        page
    }
}

/// Whether the mounted WADs have a picture.
type HasPicture<'a> = &'a dyn Fn(LumpName) -> bool;

/// The page of a lump if it can be used, and what is wrong with it.
fn read(
    lump: &[u8],
    has_picture: HasPicture<'_>,
) -> Result<(Option<InterlevelDefinition>, Vec<String>), JsonLumpError> {
    let lump = JsonLump::read(lump, "interlevel", [1, 0, 0])?;
    let mut reader = Reader::<()>::new(&lump);
    let page = page(&mut reader, &lump.data, has_picture);
    let page = page.map_err(|problem| {
        reader.report(&format!("the page is left out: {problem}"));
    });
    Ok((page.ok(), reader.problems))
}

fn page<'a>(
    reader: &mut Reader<'a>,
    data: &'a Object,
    has_picture: HasPicture<'_>,
) -> Result<InterlevelDefinition, String> {
    let known = ["music", "backgroundimage", "layers", "comment"];
    reader.check_fields("data", data, &known);
    Ok(InterlevelDefinition {
        background: picture(data, "backgroundimage", has_picture)?,
        music: name(data, "music")?,
        layers: reader.list(data, "layers", "a layer", |reader, it| {
            layer(reader, it, has_picture)
        }),
    })
}

fn layer<'a>(
    reader: &mut Reader<'a>,
    fields: &'a Object,
    has_picture: HasPicture<'_>,
) -> Result<InterlevelLayer, String> {
    reader.check_fields("layer", fields, &["anims", "conditions", "comment"]);
    let conditions = conditions(reader, fields)?;
    let read = |reader: &mut Reader<'a>, it| animation(reader, it, has_picture);
    let animations = reader.list(fields, "anims", "an animation", read);
    if animations.is_empty() {
        return Err("it has no animation".to_owned());
    }
    Ok(InterlevelLayer { animations, conditions })
}

fn animation<'a>(
    reader: &mut Reader<'a>,
    fields: &'a Object,
    has_picture: HasPicture<'_>,
) -> Result<InterlevelAnimation, String> {
    let known = ["x", "y", "frames", "conditions", "comment"];
    reader.check_fields("animation", fields, &known);
    let read = |reader: &mut Reader<'a>, it| frame(reader, it, has_picture);
    let frames = whole_list(reader, fields, "frames", read)?;
    if frames.is_empty() {
        return Err("it has no frame".to_owned());
    }
    Ok(InterlevelAnimation {
        position: [integer(fields, "x")?, integer(fields, "y")?],
        frames,
        conditions: conditions(reader, fields)?,
    })
}

/// The items of the list `key`, all of which are needed.
fn whole_list<'a, T>(
    reader: &mut Reader<'a>,
    fields: &'a Object,
    key: &'static str,
    read: impl FnMut(&mut Reader<'a>, &'a Object) -> Result<T, String>,
) -> Result<Vec<T>, String> {
    let items = reader.list(fields, key, "an item", read);
    let whole = match fields.get(key) {
        None | Some(Value::Null) => true,
        Some(list) => list.as_array().map(Vec::len) == Some(items.len()),
    };
    whole.then_some(items).ok_or_else(|| format!("it needs all its `{key}`"))
}

fn frame<'a>(
    reader: &mut Reader<'a>,
    fields: &'a Object,
    has_picture: HasPicture<'_>,
) -> Result<InterlevelFrame, String> {
    let known = ["image", "type", "duration", "maxduration", "comment"];
    reader.check_fields("frame", fields, &known);
    let kind = integer(fields, "type")?;
    let seconds = |key| {
        let seconds = number(fields, key)?;
        let positive = seconds > 0.0;
        positive
            .then_some(seconds)
            .ok_or(format!("`{key}` needs to be above 0"))
    };
    let duration = match kind & (ENDLESS | FIXED | RANDOM) {
        ENDLESS => InterlevelDuration::Endless,
        FIXED => InterlevelDuration::Fixed(tics(seconds("duration")?)),
        RANDOM => {
            let [least, most] = [seconds("duration")?, seconds("maxduration")?];
            if most < least {
                return Err("`maxduration` is below `duration`".to_owned());
            }
            InterlevelDuration::Random { least: tics(least), most: tics(most) }
        }
        _ => return Err("`type` needs one of 1, 2 and 4".to_owned()),
    };
    Ok(InterlevelFrame {
        picture: picture(fields, "image", has_picture)?,
        duration,
        random_start: kind & RANDOM_START != 0,
    })
}

fn conditions<'a>(
    reader: &mut Reader<'a>,
    fields: &'a Object,
) -> Result<Vec<InterlevelCondition>, String> {
    let all = whole_list(reader, fields, "conditions", condition)?;
    Ok(all.into_iter().flatten().collect())
}

/// A condition; `None` for one that asks nothing.
fn condition<'a>(
    reader: &mut Reader<'a>,
    fields: &'a Object,
) -> Result<Option<InterlevelCondition>, String> {
    use InterlevelCondition as Condition;

    let known = ["condition", "param", "comment"];
    reader.check_fields("condition", fields, &known);
    let map = integer(fields, "param")?;
    Ok(Some(match integer(fields, "condition")? {
        0 => return Ok(None),
        1 => Condition::MapAbove(map),
        2 => Condition::MapIs(map),
        3 => Condition::Visited(map),
        4 => Condition::NotSecret,
        5 => Condition::SecretVisited,
        6 => Condition::Tallies,
        7 => Condition::Entering,
        _ => return Err("`condition` needs to be from 0 to 7".to_owned()),
    }))
}

/// The picture that the field `key` names.
fn picture(
    fields: &Object,
    key: &str,
    has_picture: HasPicture<'_>,
) -> Result<LumpName, String> {
    let name = name(fields, key)?;
    has_picture(name)
        .then_some(name)
        .ok_or_else(|| format!("there is no picture {name}"))
}
