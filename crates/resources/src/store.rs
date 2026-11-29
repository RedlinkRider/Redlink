use std::collections::HashMap;
use std::fmt;
use std::path::Path;

use crustywad::{ParseError, Wad};

use crate::{LumpName, LumpNameError};

/// A marker-derived namespace within a classic WAD.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Namespace {
    /// Lumps outside a recognized marker block.
    Global,
    /// Lumps between sprite markers.
    Sprites,
    /// Lumps between flat markers.
    Flats,
    /// Lumps between patch markers.
    Patches,
    /// Lumps between colormap markers.
    Colormaps,
    /// Lumps between texture markers.
    Textures,
}

/// The WAD container kind recorded in its header.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WadKind {
    /// A base game data WAD.
    Iwad,
    /// A patch or add-on WAD.
    Pwad,
    /// A non-standard identifier accepted by an externally configured parser.
    Unknown([u8; 4]),
}

impl From<crustywad::WadKind> for WadKind {
    fn from(kind: crustywad::WadKind) -> Self {
        match kind {
            crustywad::WadKind::Iwad => Self::Iwad,
            crustywad::WadKind::Pwad => Self::Pwad,
            crustywad::WadKind::Unknown(identifier) => {
                Self::Unknown(identifier)
            }
        }
    }
}

/// Identifies one mounted source for the lifetime of a [`ResourceStore`].
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct MountId(u32);

/// A stable reference to one directory entry in a mounted source.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ResourceId {
    mount: MountId,
    entry: usize,
}

impl ResourceId {
    /// Mount containing this entry.
    #[must_use]
    pub const fn mount(self) -> MountId {
        self.mount
    }

    /// Directory index within the mount.
    #[must_use]
    pub const fn entry(self) -> usize {
        self.entry
    }
}

/// Information about one resolved resource entry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ResourceInfo {
    /// Stable entry reference.
    pub id: ResourceId,
    /// Normalized WAD lump name.
    pub name: LumpName,
    /// Namespace assigned from marker blocks.
    pub namespace: Namespace,
    /// Byte length of the lump.
    pub length: usize,
}

/// An error while mounting or accessing a resource.
#[derive(Debug)]
pub enum ResourceError {
    /// The WAD parser rejected the source.
    Parse {
        /// User-facing source label supplied for the mount attempt.
        source_label: String,
        /// The parser's detailed failure.
        error: ParseError,
    },
    /// A parsed WAD contains a name that Redlink cannot represent.
    InvalidLumpName {
        /// User-facing source label supplied for the mount attempt.
        source_label: String,
        /// Directory entry containing the invalid name.
        entry: usize,
        /// The name validation failure.
        error: LumpNameError,
    },
    /// A resource ID does not identify an entry in this store.
    InvalidResourceId(ResourceId),
    /// More mounts were requested than the store can identify.
    TooManyMounts,
}

impl fmt::Display for ResourceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse { source_label, error } => write!(
                formatter,
                "could not parse WAD `{source_label}`: {error}"
            ),
            Self::InvalidLumpName { source_label, entry, error } => {
                write!(
                    formatter,
                    "WAD `{source_label}` has an invalid name at directory entry {entry}: {error}"
                )
            }
            Self::InvalidResourceId(id) => write!(
                formatter,
                "invalid resource ID {}:{}",
                id.mount.0, id.entry
            ),
            Self::TooManyMounts => {
                formatter.write_str("too many mounted resource sources")
            }
        }
    }
}

impl std::error::Error for ResourceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Parse { error, .. } => Some(error),
            Self::InvalidLumpName { error, .. } => Some(error),
            Self::InvalidResourceId(_) | Self::TooManyMounts => None,
        }
    }
}

struct Mount {
    id: MountId,
    kind: WadKind,
    source_label: String,
    wad: Wad,
    entries: Vec<Entry>,
}

struct Entry {
    name: LumpName,
    original_name: String,
    namespace: Namespace,
    is_marker: bool,
}

/// An ordered collection of mounted Doom resources.
///
/// Later mounted WADs override earlier WADs for the same `(namespace, name)`.
/// Within a WAD, later directory entries take precedence. All original entries
/// remain addressable by [`ResourceId`], so callers can still preserve or
/// inspect directory order.
#[derive(Default)]
pub struct ResourceStore {
    mounts: Vec<Mount>,
    resolved: HashMap<(Namespace, LumpName), ResourceId>,
}

impl ResourceStore {
    /// Creates an empty resource store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses and mounts a WAD from a path.
    pub fn mount_wad_path(
        &mut self,
        path: impl AsRef<Path>,
    ) -> Result<MountId, ResourceError> {
        let path = path.as_ref();
        let source_label = path.display().to_string();
        let wad = Wad::from_path(path).map_err(|error| {
            ResourceError::Parse { source_label: source_label.clone(), error }
        })?;
        self.mount_wad(source_label, wad)
    }

    /// Parses and mounts a WAD from owned bytes.
    pub fn mount_wad_bytes(
        &mut self,
        source_label: impl Into<String>,
        bytes: impl Into<Vec<u8>>,
    ) -> Result<MountId, ResourceError> {
        let source_label = source_label.into();
        let wad = Wad::from_bytes(bytes).map_err(|error| {
            ResourceError::Parse { source_label: source_label.clone(), error }
        })?;
        self.mount_wad(source_label, wad)
    }

    fn mount_wad(
        &mut self,
        source_label: String,
        wad: Wad,
    ) -> Result<MountId, ResourceError> {
        let mount = MountId(
            u32::try_from(self.mounts.len())
                .map_err(|_| ResourceError::TooManyMounts)?,
        );
        let entries = classify_entries(&source_label, &wad)?;

        for (entry, item) in entries.iter().enumerate() {
            if !item.is_marker {
                self.resolved.insert(
                    (item.namespace, item.name),
                    ResourceId { mount, entry },
                );
            }
        }

        self.mounts.push(Mount {
            id: mount,
            kind: wad.kind().into(),
            source_label,
            wad,
            entries,
        });
        Ok(mount)
    }

    /// Returns the newest matching resource in a namespace.
    #[must_use]
    pub fn find(
        &self,
        namespace: Namespace,
        name: LumpName,
    ) -> Option<ResourceId> {
        self.resolved.get(&(namespace, name)).copied()
    }

    /// Returns metadata for one resource entry.
    #[must_use]
    pub fn info(&self, id: ResourceId) -> Option<ResourceInfo> {
        let mount = self.mounts.get(id.mount.0 as usize)?;
        if mount.id != id.mount {
            return None;
        }
        let entry = mount.entries.get(id.entry)?;
        Some(ResourceInfo {
            id,
            name: entry.name,
            namespace: entry.namespace,
            length: mount.wad.lump(id.entry).map_or(0, |lump| lump.size()),
        })
    }

    /// Returns the original WAD directory spelling for an entry.
    #[must_use]
    pub fn original_name(&self, id: ResourceId) -> Option<&str> {
        let mount = self.mounts.get(id.mount.0 as usize)?;
        (mount.id == id.mount)
            .then(|| mount.entries.get(id.entry))
            .flatten()
            .map(|entry| entry.original_name.as_str())
    }

    /// Iterates every entry in a mount in its original directory order.
    ///
    /// The iterator includes marker entries, which do not participate in
    /// name resolution but can be significant to format-aware callers.
    pub fn mount_entries(
        &self,
        mount: MountId,
    ) -> Option<impl ExactSizeIterator<Item = ResourceId> + '_> {
        let item = self.mounts.get(mount.0 as usize)?;
        (item.id == mount).then(|| {
            (0..item.entries.len())
                .map(move |entry| ResourceId { mount, entry })
        })
    }

    /// Returns raw, parser-validated bytes for one resource entry.
    pub fn bytes(&self, id: ResourceId) -> Result<&[u8], ResourceError> {
        let mount = self
            .mounts
            .get(id.mount.0 as usize)
            .filter(|mount| mount.id == id.mount)
            .ok_or(ResourceError::InvalidResourceId(id))?;
        mount
            .wad
            .lump_bytes(id.entry)
            .ok_or(ResourceError::InvalidResourceId(id))
    }

    /// Returns a mounted WAD's kind, if it belongs to this store.
    #[must_use]
    pub fn mount_kind(&self, mount: MountId) -> Option<WadKind> {
        self.mounts
            .get(mount.0 as usize)
            .filter(|item| item.id == mount)
            .map(|item| item.kind)
    }

    /// Returns the source label supplied when the WAD was mounted.
    #[must_use]
    pub fn mount_source(&self, mount: MountId) -> Option<&str> {
        self.mounts
            .get(mount.0 as usize)
            .filter(|item| item.id == mount)
            .map(|item| item.source_label.as_str())
    }
}

fn classify_entries(
    source_label: &str,
    wad: &Wad,
) -> Result<Vec<Entry>, ResourceError> {
    let mut namespace = Namespace::Global;
    wad.lumps()
        .iter()
        .enumerate()
        .map(|(index, lump)| {
            let original_name = lump.name().to_owned();
            let name = LumpName::parse(&original_name).map_err(|error| {
                ResourceError::InvalidLumpName {
                    source_label: source_label.to_owned(),
                    entry: index,
                    error,
                }
            })?;
            let start = marker_start(name);
            if let Some(next) = start {
                namespace = next;
            }
            let end = marker_end(name, namespace);
            let entry = Entry {
                name,
                original_name,
                namespace,
                is_marker: start.is_some() || end,
            };
            if end {
                namespace = Namespace::Global;
            }
            Ok(entry)
        })
        .collect()
}

fn marker_start(name: LumpName) -> Option<Namespace> {
    match name.as_str() {
        "S_START" | "SS_START" => Some(Namespace::Sprites),
        "F_START" | "FF_START" => Some(Namespace::Flats),
        "P_START" | "PP_START" => Some(Namespace::Patches),
        "C_START" | "CC_START" => Some(Namespace::Colormaps),
        "TX_START" => Some(Namespace::Textures),
        _ => None,
    }
}

fn marker_end(name: LumpName, namespace: Namespace) -> bool {
    matches!(
        (name.as_str(), namespace),
        ("S_END" | "SS_END", Namespace::Sprites)
            | ("F_END" | "FF_END", Namespace::Flats)
            | ("P_END" | "PP_END", Namespace::Patches)
            | ("C_END" | "CC_END", Namespace::Colormaps)
            | ("TX_END", Namespace::Textures)
    )
}
