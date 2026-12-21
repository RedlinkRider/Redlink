//! Boom's texture-definition lumps: `ANIMATED` and `SWITCHES`.
//!
//! Both are arrays of fixed-size records with NUL-padded nine-byte names.
//! The layouts are those documented for Boom's `SWANTBLS` tool; they are
//! decoded strictly, like every other lump.

use crate::{LumpName, ResourceError, ResourceId, ResourceStore};

/// Bytes of one `ANIMATED` record: kind, last name, first name, speed.
const ANIMATED_RECORD: usize = 23;
/// Kind byte that ends an `ANIMATED` lump.
const ANIMATED_END: u8 = 0xFF;
/// Bytes of one `SWITCHES` record: two names and a game-version number.
const SWITCHES_RECORD: usize = 20;
const NAME_FIELD: usize = 9;
/// Most records either lump may hold. Scene building and every frame's
/// animation pass do work per record, so an untrusted lump must not make
/// that unbounded; real lumps hold a few hundred.
const MAX_RECORDS: usize = 4096;

fn too_many() -> String {
    format!("more than {MAX_RECORDS} records")
}

/// One animated range from an `ANIMATED` lump.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AnimatedDefinition {
    /// Whether the range is of wall textures; otherwise of flats.
    pub wall_texture: bool,
    /// First member of the range.
    pub first: LumpName,
    /// Last member of the range.
    pub last: LumpName,
    /// Tics each frame is shown for, as stored; not range-checked.
    pub tics: i32,
}

/// One switch texture pair from a `SWITCHES` lump.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SwitchDefinition {
    /// The two looks a press exchanges.
    pub textures: [LumpName; 2],
    /// Lowest game version using the pair: 1 shareware, 2 registered,
    /// 3 commercial.
    pub game_version: i16,
}

/// Reads a NUL-padded name field of [`NAME_FIELD`] bytes.
fn name_field(bytes: &[u8]) -> Result<LumpName, String> {
    let end = bytes.iter().position(|byte| *byte == 0).unwrap_or(bytes.len());
    let text = bytes
        .get(..end)
        .and_then(|name| std::str::from_utf8(name).ok())
        .ok_or("a name is not valid text")?;
    LumpName::parse(text).map_err(|error| error.to_string())
}

fn parse_animated(bytes: &[u8]) -> Result<Vec<AnimatedDefinition>, String> {
    let mut definitions = Vec::new();
    for record in bytes.chunks(ANIMATED_RECORD) {
        let Some((&kind, fields)) = record.split_first() else { break };
        if kind == ANIMATED_END {
            return Ok(definitions);
        }
        let (Some(last), Some(first), Some(speed)) = (
            fields.get(..NAME_FIELD),
            fields.get(NAME_FIELD..2 * NAME_FIELD),
            fields
                .get(2 * NAME_FIELD..)
                .and_then(|speed| <[u8; 4]>::try_from(speed).ok()),
        ) else {
            return Err("the last record is truncated".to_owned());
        };
        if definitions.len() == MAX_RECORDS {
            return Err(too_many());
        }
        definitions.push(AnimatedDefinition {
            // As in Boom, any nonzero kind is a range of wall textures;
            // later tools use the higher bits as hints.
            wall_texture: kind != 0,
            first: name_field(first)?,
            last: name_field(last)?,
            tics: i32::from_le_bytes(speed),
        });
    }
    Err("the end marker is missing".to_owned())
}

fn parse_switches(bytes: &[u8]) -> Result<Vec<SwitchDefinition>, String> {
    let mut definitions = Vec::new();
    for record in bytes.chunks(SWITCHES_RECORD) {
        let (Some(first), Some(second), Some(version)) = (
            record.get(..NAME_FIELD),
            record.get(NAME_FIELD..2 * NAME_FIELD),
            record
                .get(2 * NAME_FIELD..)
                .and_then(|version| <[u8; 2]>::try_from(version).ok()),
        ) else {
            return Err("the last record is truncated".to_owned());
        };
        let game_version = i16::from_le_bytes(version);
        // A record with game version 0 ends the list.
        if game_version == 0 {
            return Ok(definitions);
        }
        if definitions.len() == MAX_RECORDS {
            return Err(too_many());
        }
        definitions.push(SwitchDefinition {
            textures: [name_field(first)?, name_field(second)?],
            game_version,
        });
    }
    Err("the end record is missing".to_owned())
}

impl ResourceStore {
    /// Strictly decodes a Boom `ANIMATED` entry.
    ///
    /// ```no_run
    /// use redlink_resources::{LumpName, Namespace, ResourceStore};
    ///
    /// let (store, _) = ResourceStore::mount_game("DOOM2.WAD", &["boom.wad"])?;
    /// let find = |name| store.find(Namespace::Global, LumpName::parse(name).ok()?);
    /// if let Some(id) = find("ANIMATED") {
    ///     for range in store.decode_animated(id)? {
    ///         println!("{} to {}, {} tics", range.first, range.last, range.tics);
    ///     }
    /// }
    /// if let Some(id) = find("SWITCHES") {
    ///     for switch in store.decode_switches(id)? {
    ///         let [released, pressed] = switch.textures;
    ///         println!("{released} becomes {pressed}");
    ///     }
    /// }
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`ResourceError::InvalidResourceId`] for an ID that cannot be
    /// resolved, or [`ResourceError::GraphicsDecode`] for a truncated list,
    /// one without its end marker, and an invalid name.
    pub fn decode_animated(
        &self,
        id: ResourceId,
    ) -> Result<Vec<AnimatedDefinition>, ResourceError> {
        parse_animated(self.bytes(id)?)
            .map_err(|error| self.graphics_error(id, "ANIMATED", error))
    }

    /// Strictly decodes a Boom `SWITCHES` entry.
    /// See the [example](Self::decode_animated).
    ///
    /// # Errors
    ///
    /// Fails as [`Self::decode_animated`] does.
    pub fn decode_switches(
        &self,
        id: ResourceId,
    ) -> Result<Vec<SwitchDefinition>, ResourceError> {
        parse_switches(self.bytes(id)?)
            .map_err(|error| self.graphics_error(id, "SWITCHES", error))
    }
}
