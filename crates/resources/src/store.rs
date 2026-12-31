//! Mounts WADs and looks up their entries, later mounts first.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::OnceLock;

use crustywad::Wad;
use crustywad::map::MapGroup;
use redlink_definitions::{
    FinaleDefinition, GameDefinitions, InterlevelDefinition,
};
use thiserror::Error;
use tracing::{debug, info};

use crate::checksum::{WadIdentity, checksum};
use crate::graphics::{SpriteRotation, SpriteRotations};
use crate::iwad::{self, IwadProfile};
use crate::load_list::WadFile;
use crate::patches::PatchFile;
use crate::{
    DemoLoopPage, GameConf, LumpName, LumpNameError, SkyDefinitions, StatusBars,
};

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
    /// Lumps between high-resolution markers: larger pictures for walls,
    /// flats, sprites and screens of the same name. Source: ZDoom's
    /// `HI_START`.
    HighResolution,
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
/// Later mounts compare greater.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct MountId(u32);

/// A directory entry in one store. Later mounts preserve existing IDs.
/// Use this ID only with the store that issued it. Another store may reuse
/// the same indices for unrelated entries.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ResourceId {
    mount: MountId,
    entry: usize,
}

impl ResourceId {
    /// Mount containing this entry. See the [example](ResourceStore).
    #[must_use]
    pub const fn mount(self) -> MountId {
        self.mount
    }

    /// Directory index within the mount. See the [example](ResourceStore).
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
#[derive(Debug, Error)]
pub enum ResourceError {
    /// A WAD or patch file could not be read.
    #[error("could not read `{source_label}`: {error}")]
    Read {
        /// Path used to open the file.
        source_label: String,
        /// File I/O failure.
        #[source]
        error: std::io::Error,
    },
    /// The WAD parser rejected the source.
    #[error("could not parse WAD `{source_label}`: {error}")]
    Parse {
        /// User-facing source label supplied for the mount attempt.
        source_label: String,
        /// The parser failure, exposed through the standard error interface.
        #[source]
        error: Box<dyn std::error::Error + Send + Sync>,
    },
    /// A parsed WAD contains a name that Redlink cannot represent.
    #[error(
        "WAD `{source_label}` has an invalid name at directory entry {entry}: {error}"
    )]
    InvalidLumpName {
        /// User-facing source label supplied for the mount attempt.
        source_label: String,
        /// Directory entry containing the invalid name.
        entry: usize,
        /// The name validation failure.
        #[source]
        error: LumpNameError,
    },
    /// No mounted WAD holds the map.
    #[error("the selected map {0} is not present in the mounted WADs")]
    MissingMap(LumpName),
    /// A resource ID does not identify an entry in this store.
    #[error("invalid resource ID {mount}:{entry}", mount = .0.mount.0, entry = .0.entry)]
    InvalidResourceId(ResourceId),
    /// A graphics entry could not be decoded.
    #[error(
        "could not decode {format} resource {name} at entry {entry} in WAD `{source_label}`: {detail}"
    )]
    GraphicsDecode {
        /// Mounted source containing the entry.
        source_label: String,
        /// Directory entry containing the malformed content.
        entry: usize,
        /// Normalized lump name.
        name: LumpName,
        /// Classic graphics format expected by the caller.
        format: &'static str,
        /// Parser diagnostic without exposing its concrete error type.
        detail: String,
    },
    /// An audio entry could not be decoded.
    #[error(
        "could not decode {format} resource {name} at entry {entry} in WAD `{source_label}`: {error}"
    )]
    AudioDecode {
        /// Mounted source containing the entry.
        source_label: String,
        /// Directory entry containing the malformed content.
        entry: usize,
        /// Normalized lump name.
        name: LumpName,
        /// Audio format expected by the caller.
        format: &'static str,
        /// Parser or policy failure.
        #[source]
        error: Box<dyn std::error::Error + Send + Sync>,
    },
    /// A resource ID identifies an entry, but not a discovered map marker.
    #[error("resource {0:?} is not a map marker")]
    NotMap(ResourceId),
    /// A discovered map could not be assembled.
    #[error(
        "could not decode map {name} at entry {entry} in WAD `{source_label}`: {detail}"
    )]
    MapDecode {
        /// Mounted source containing the map.
        source_label: String,
        /// Directory entry containing the map marker.
        entry: usize,
        /// Normalized map marker name.
        name: LumpName,
        /// Parser diagnostic without exposing its concrete error type.
        detail: String,
    },
    /// More mounts were requested than the store can identify.
    #[error("too many mounted resource sources")]
    TooManyMounts,
    /// A mount ID names no mounted WAD.
    #[error("the mounted WAD is unavailable in the resource store")]
    UnknownMount,
    /// No IWAD adapter recognizes the base WAD.
    #[error("no supported IWAD adapter matched {0:?}")]
    UnsupportedIwad(String),
    /// Add-on WADs were given with a shareware IWAD. Source: `D_DoomMain`.
    #[error("You cannot -file with the shareware version. Register!")]
    SharewareAddOns,
    /// A lump every game needs is missing.
    #[error("required IWAD resource {0} is missing")]
    MissingRequiredLump(&'static str),
    /// `PLAYPAL` holds no palette.
    #[error("PLAYPAL contains no palettes")]
    EmptyPaletteSet,
}

struct Mount {
    id: MountId,
    kind: WadKind,
    source_label: String,
    /// Checksum of the whole file.
    md5: String,
    wad: Wad,
    profile: Option<IwadProfile>,
    entries: Vec<Entry>,
    map_names: HashSet<LumpName>,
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
///
/// ```
/// use redlink_resources::{LumpName, Namespace, ResourceStore, WadKind};
///
/// // An add-on WAD with one five-byte lump, then its directory.
/// let mut wad = b"PWAD".to_vec();
/// wad.extend(1_i32.to_le_bytes());
/// wad.extend(17_i32.to_le_bytes());
/// wad.extend(b"hello");
/// wad.extend(12_i32.to_le_bytes());
/// wad.extend(5_i32.to_le_bytes());
/// wad.extend(b"note\0\0\0\0");
///
/// let mut store = ResourceStore::new();
/// let mount = store.mount_wad_bytes("notes.wad", wad)?;
/// assert_eq!(store.mount_kind(mount), Some(WadKind::Pwad));
/// assert_eq!(store.mount_source(mount), Some("notes.wad"));
///
/// let name = LumpName::parse("NOTE")?;
/// let id = store.find(Namespace::Global, name).ok_or("no lump")?;
/// assert_eq!((id.mount(), id.entry()), (mount, 0));
/// assert_eq!(store.bytes(id)?, b"hello");
/// assert_eq!(store.original_name(id), Some("note"));
/// assert_eq!(store.info(id).map(|info| info.length), Some(5));
///
/// // It holds no map, and it is no base game.
/// assert!(store.map_names().is_empty());
/// assert_eq!(store.iwad_profile(mount), None);
/// assert!(store.require_iwad_profile(mount).is_err());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Default)]
pub struct ResourceStore {
    mounts: Vec<Mount>,
    /// The base IWAD, if WADs are mounted below it.
    pub(crate) base: Option<MountId>,
    /// What the WADs the game launched with ask for.
    pub(crate) game_conf: GameConf,
    resolved: HashMap<(Namespace, LumpName), ResourceId>,
    maps: HashMap<LumpName, ResourceId>,
    /// Built on first use after the last mount.
    sprite_rotations: OnceLock<SpriteRotations>,
    /// Patches from files of their own, in the order given.
    pub(crate) patches: Vec<PatchFile>,
    /// Built on first use after the last mount.
    pub(crate) game_definitions: OnceLock<&'static GameDefinitions>,
    /// Those for WADs that ask for an older `CompatibilityStandard`, in the
    /// order of its variants.
    pub(crate) older_definitions: [OnceLock<&'static GameDefinitions>; 5],
    /// Read on first use after the last mount.
    pub(crate) sky_definitions: OnceLock<SkyDefinitions>,
    /// Read on first use after the last mount.
    pub(crate) demo_loop: OnceLock<Vec<DemoLoopPage>>,
    /// Read on first use after the last mount.
    pub(crate) status_bars: OnceLock<Option<StatusBars>>,
    /// The endings that maps name, read on first use after the last mount.
    pub(crate) own_endings:
        OnceLock<BTreeMap<LumpName, &'static FinaleDefinition>>,
    /// The pages between maps that maps name, read on first use after the
    /// last mount.
    pub(crate) interlevels: OnceLock<BTreeMap<LumpName, InterlevelDefinition>>,
}

impl std::fmt::Debug for ResourceStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ResourceStore")
            .field("mounts", &self.mounts.len())
            .field("resolved", &self.resolved.len())
            .field("maps", &self.maps.len())
            .finish_non_exhaustive()
    }
}

impl ResourceStore {
    pub(crate) fn mount_ids(
        &self,
    ) -> impl ExactSizeIterator<Item = MountId> + '_ {
        self.mounts.iter().map(|mount| mount.id)
    }

    /// The file name and checksum of every mounted WAD, in mount order.
    ///
    /// ```
    /// use redlink_resources::ResourceStore;
    ///
    /// let mut store = ResourceStore::new();
    /// let empty = [&b"PWAD"[..], &[0; 4], &12_i32.to_le_bytes()].concat();
    /// store.mount_wad_bytes("wads/empty.wad", empty)?;
    /// let wad = store.mounted_wads().next().ok_or("no WAD")?;
    /// assert_eq!((wad.file_name, wad.md5.len()), ("empty.wad", 32));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn mounted_wads(
        &self,
    ) -> impl ExactSizeIterator<Item = WadIdentity<'_>> {
        self.mounts.iter().map(|mount| WadIdentity {
            file_name: file_name(&mount.source_label),
            md5: &mount.md5,
        })
    }

    fn mount(&self, id: MountId) -> Option<&Mount> {
        self.mounts.get(id.0 as usize).filter(|mount| mount.id == id)
    }

    pub(crate) fn wad(&self, id: MountId) -> Option<&Wad> {
        self.mount(id).map(|mount| &mount.wad)
    }

    fn entry(&self, id: ResourceId) -> Option<&Entry> {
        self.mount(id.mount)?.entries.get(id.entry)
    }

    /// The mount named as the base, or else the first IWAD, as startup mounts
    /// it before any add-on.
    fn base_iwad(&self) -> Option<&Mount> {
        if let Some(base) = self.base {
            return self.mount(base);
        }
        self.mounts.iter().find(|mount| mount.kind == WadKind::Iwad)
    }

    pub(crate) fn is_base_iwad(&self, id: MountId) -> bool {
        self.base_iwad().is_some_and(|mount| mount.id == id)
    }

    /// What the `GAMECONF` lumps of the WADs that [`Self::mount_game`] was
    /// given ask for together.
    ///
    /// ```
    /// use redlink_resources::{GameConf, ResourceStore};
    ///
    /// assert_eq!(*ResourceStore::new().game_conf(), GameConf::default());
    /// ```
    #[must_use]
    pub const fn game_conf(&self) -> &GameConf {
        &self.game_conf
    }

    /// Creates an empty resource store. See the [example](Self).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads the entire WAD and mounts it after parsing.
    /// See the [example](Self::mount_entries).
    ///
    /// # Errors
    ///
    /// Reports file read and parse errors with the source path. A failed
    /// read or parse leaves the existing mounts and lookups intact.
    pub fn mount_wad_path(
        &mut self,
        path: impl AsRef<Path>,
    ) -> Result<MountId, ResourceError> {
        self.mount_file(WadFile::open(path.as_ref())?)
    }

    pub(crate) fn mount_file(
        &mut self,
        file: WadFile,
    ) -> Result<MountId, ResourceError> {
        self.mount_wad(file.source_label(), file.wad, file.md5)
    }

    /// Parses and mounts a WAD from owned bytes.
    ///
    /// # Errors
    ///
    /// Invalid WAD data fails before a mount is added.
    ///
    /// ```
    /// use std::error::Error;
    /// use redlink_resources::{ResourceError, ResourceStore};
    /// let mut store = ResourceStore::new();
    /// let result = store.mount_wad_bytes("truncated", b"PWAD".to_vec());
    /// assert!(matches!(&result, Err(ResourceError::Parse { .. })));
    /// assert!(result.err().and_then(|error| error.source().map(ToString::to_string)).is_some());
    /// assert!(store.map_names().is_empty());
    /// ```
    pub fn mount_wad_bytes(
        &mut self,
        source_label: impl Into<String>,
        bytes: impl Into<Vec<u8>>,
    ) -> Result<MountId, ResourceError> {
        let source_label = source_label.into();
        let bytes = bytes.into();
        let md5 = checksum(&bytes);
        let wad =
            Wad::from_bytes(bytes).map_err(|error| ResourceError::Parse {
                source_label: source_label.clone(),
                error: Box::new(error),
            })?;
        self.mount_wad(source_label, wad, md5)
    }

    fn mount_wad(
        &mut self,
        source_label: String,
        wad: Wad,
        md5: String,
    ) -> Result<MountId, ResourceError> {
        let mount = MountId(
            u32::try_from(self.mounts.len())
                .map_err(|_| ResourceError::TooManyMounts)?,
        );
        let entries = classify_entries(&source_label, &wad)?;
        let map_groups = wad.map_groups();
        let kind = WadKind::from(wad.kind());
        let profile = if kind == WadKind::Iwad {
            identify_iwad(&source_label, &wad, &map_groups, &md5)
        } else {
            None
        };

        self.sprite_rotations = OnceLock::new();
        self.forget_definitions();
        for (entry, item) in entries.iter().enumerate() {
            if !item.is_marker {
                self.resolved.insert(
                    (item.namespace, item.name),
                    ResourceId { mount, entry },
                );
            }
        }
        let mut map_names = HashSet::new();
        for group in map_groups {
            let name = entries
                .get(group.marker_index)
                .map(|entry| entry.name)
                .ok_or(ResourceError::InvalidResourceId(ResourceId {
                    mount,
                    entry: group.marker_index,
                }))?;
            self.maps
                .insert(name, ResourceId { mount, entry: group.marker_index });
            map_names.insert(name);
        }

        info!(
            source = %source_label,
            lumps = entries.len(),
            maps = map_names.len(),
            "mounted WAD"
        );
        self.mounts.push(Mount {
            id: mount,
            kind,
            source_label,
            md5,
            wad,
            profile,
            entries,
            map_names,
        });
        Ok(mount)
    }

    /// Looks up a resource by namespace and normalized name.
    ///
    /// The last matching mounted WAD wins. Within that WAD, the last matching
    /// directory entry wins. Marker entries do not participate in lookup.
    /// See the [example](Self).
    #[must_use]
    pub fn find(
        &self,
        namespace: Namespace,
        name: LumpName,
    ) -> Option<ResourceId> {
        self.resolved.get(&(namespace, name)).copied()
    }

    /// The sprite lump showing `frame` of `sprite` from `rotation`, 1 for
    /// the front to 8, matched by lump name as the original does.
    ///
    /// ```
    /// use redlink_resources::{Namespace, ResourceError, ResourceStore};
    ///
    /// fn sprite(store: &ResourceStore) -> Result<(), ResourceError> {
    ///     if let Some(view) = store.sprite_rotation("TROO", 'A', 1)
    ///         && let Some(id) = store.find(Namespace::Sprites, view.lump)
    ///     {
    ///         let picture = store.decode_picture(id)?;
    ///         println!("{} pixels wide, mirrored={}", picture.width, view.flipped);
    ///     }
    ///     Ok(())
    /// }
    /// ```
    #[must_use]
    pub fn sprite_rotation(
        &self,
        sprite: &str,
        frame: char,
        rotation: u8,
    ) -> Option<SpriteRotation> {
        self.sprite_rotations
            .get_or_init(|| SpriteRotations::new(self))
            .get(sprite, frame, rotation)
    }

    /// The patch of this name. A high-resolution picture only counts where
    /// there is nothing that it could stand for.
    pub(crate) fn find_latest_patch(
        &self,
        name: LumpName,
    ) -> Option<ResourceId> {
        [Namespace::Patches, Namespace::Sprites, Namespace::Global]
            .into_iter()
            .filter_map(|namespace| self.resolved.get(&(namespace, name)))
            .copied()
            .max_by_key(|id| (id.mount.0, id.entry))
            .or_else(|| self.find(Namespace::HighResolution, name))
    }

    pub(crate) fn resolved_in_namespace(
        &self,
        namespace: Namespace,
    ) -> impl Iterator<Item = (LumpName, ResourceId)> + '_ {
        self.resolved.iter().filter_map(move |((candidate, name), id)| {
            (*candidate == namespace).then_some((*name, *id))
        })
    }

    /// Returns the newest complete map group with the requested marker name.
    ///
    /// Map replacement is group-based: data lumps are never merged between
    /// mounted WADs. See the [example](Self::mount_game).
    #[must_use]
    pub fn find_map(&self, name: LumpName) -> Option<ResourceId> {
        self.maps.get(&name).copied()
    }

    /// Marker names of every map the mounted sources hold, in name order.
    /// See the [example](Self).
    #[must_use]
    pub fn map_names(&self) -> Vec<LumpName> {
        let mut names: Vec<_> = self.maps.keys().copied().collect();
        names.sort_unstable();
        names
    }

    /// Returns metadata for one resource entry. See the [example](Self).
    #[must_use]
    pub fn info(&self, id: ResourceId) -> Option<ResourceInfo> {
        let mount = self.mount(id.mount)?;
        let entry = mount.entries.get(id.entry)?;
        Some(ResourceInfo {
            id,
            name: entry.name,
            namespace: entry.namespace,
            length: mount.wad.lump(id.entry).map_or(0, |lump| lump.size()),
        })
    }

    /// Returns the original WAD directory spelling for an entry.
    /// See the [example](Self).
    #[must_use]
    pub fn original_name(&self, id: ResourceId) -> Option<&str> {
        self.entry(id).map(|entry| entry.original_name.as_str())
    }

    /// Iterates every entry in a mount in its original directory order.
    ///
    /// The iterator includes marker entries, which do not participate in
    /// name resolution but can be significant to format-aware callers.
    ///
    /// ```
    /// use redlink_resources::{ResourceError, ResourceStore};
    ///
    /// fn list(store: &mut ResourceStore, path: &str) -> Result<(), ResourceError> {
    ///     let mount = store.mount_wad_path(path)?;
    ///     if let Some(entries) = store.mount_entries(mount) {
    ///         for id in entries {
    ///             if let Some(info) = store.info(id) {
    ///                 let current = store.find(info.namespace, info.name) == Some(id);
    ///                 println!("{} ({} bytes) selected={current}", info.name, store.bytes(id)?.len());
    ///             }
    ///         }
    ///     }
    ///     Ok(())
    /// }
    /// ```
    pub fn mount_entries(
        &self,
        mount: MountId,
    ) -> Option<impl ExactSizeIterator<Item = ResourceId> + '_> {
        let entries = 0..self.mount(mount)?.entries.len();
        Some(entries.map(move |entry| ResourceId { mount, entry }))
    }

    /// Borrows the raw bytes of an entry from this store.
    /// See the [example](Self).
    ///
    /// # Errors
    ///
    /// Returns [`ResourceError::InvalidResourceId`] when the ID cannot be
    /// resolved. Only pass IDs issued by this store. An identical ID issued
    /// by another store can resolve to unrelated bytes.
    pub fn bytes(&self, id: ResourceId) -> Result<&[u8], ResourceError> {
        self.wad(id.mount)
            .and_then(|wad| wad.lump_bytes(id.entry))
            .ok_or(ResourceError::InvalidResourceId(id))
    }

    /// Returns a mounted WAD's kind, if it belongs to this store.
    /// See the [example](Self).
    #[must_use]
    pub fn mount_kind(&self, mount: MountId) -> Option<WadKind> {
        self.mount(mount).map(|mount| mount.kind)
    }

    /// Returns the detected identity of a mounted IWAD.
    /// See the [example](Self).
    #[must_use]
    pub fn iwad_profile(&self, mount: MountId) -> Option<IwadProfile> {
        self.mount(mount)?.profile
    }

    /// Returns the profile of the base IWAD, when recognized.
    ///
    /// Startup mounts the base IWAD before add-ons. This lookup lets later
    /// scene reloads retain that edition's static presentation metadata.
    /// See the [example](Self::mount_game).
    #[must_use]
    pub fn base_iwad_profile(&self) -> Option<IwadProfile> {
        self.base_iwad()?.profile
    }

    /// Returns whether the base IWAD contains the named map marker.
    /// See the [example](Self::mount_game).
    #[must_use]
    pub fn base_iwad_has_map(&self, name: LumpName) -> bool {
        self.base_iwad().is_some_and(|mount| mount.map_names.contains(&name))
    }

    /// Returns whether the base IWAD has a resource in the named namespace.
    /// See the [example](Self::mount_game).
    #[must_use]
    pub fn base_iwad_has_lump(
        &self,
        namespace: Namespace,
        name: LumpName,
    ) -> bool {
        self.base_iwad().is_some_and(|mount| {
            mount.entries.iter().any(|entry| {
                entry.name == name
                    && entry.namespace == namespace
                    && !entry.is_marker
            })
        })
    }

    /// Returns the source label supplied when the WAD was mounted.
    /// See the [example](Self).
    #[must_use]
    pub fn mount_source(&self, mount: MountId) -> Option<&str> {
        self.mount(mount).map(|mount| mount.source_label.as_str())
    }

    pub(crate) fn audio_error(
        &self,
        id: ResourceId,
        format: &'static str,
        error: impl std::error::Error + Send + Sync + 'static,
    ) -> ResourceError {
        ResourceError::AudioDecode {
            source_label: self.source_label(id),
            entry: id.entry,
            name: self.entry_name(id),
            format,
            error: Box::new(error),
        }
    }

    pub(crate) fn graphics_error(
        &self,
        id: ResourceId,
        format: &'static str,
        error: impl std::fmt::Display,
    ) -> ResourceError {
        ResourceError::GraphicsDecode {
            source_label: self.source_label(id),
            entry: id.entry,
            name: self.entry_name(id),
            format,
            detail: error.to_string(),
        }
    }

    pub(crate) fn map_error(
        &self,
        id: ResourceId,
        error: impl std::fmt::Display,
    ) -> ResourceError {
        ResourceError::MapDecode {
            source_label: self.source_label(id),
            entry: id.entry,
            name: self.entry_name(id),
            detail: error.to_string(),
        }
    }

    fn source_label(&self, id: ResourceId) -> String {
        self.mount_source(id.mount).unwrap_or("<invalid mount>").to_owned()
    }

    fn entry_name(&self, id: ResourceId) -> LumpName {
        self.entry(id).map_or_else(LumpName::default, |entry| entry.name)
    }
}

/// The file name at the end of a source label.
pub(crate) fn file_name(source_label: &str) -> &str {
    Path::new(source_label)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
}

fn identify_iwad(
    source_label: &str,
    wad: &Wad,
    map_groups: &[MapGroup],
    md5: &str,
) -> Option<IwadProfile> {
    let file_name = file_name(source_label);
    match iwad::identify(Some(md5), file_name, wad, map_groups) {
        Ok(Some((profile, method))) => {
            info!(
                source = %source_label,
                game = profile.display_name,
                method = ?method,
                "recognized the base game"
            );
            Some(profile)
        }
        Ok(None) => {
            debug!(source = %source_label, profile = "unknown", "IWAD identification");
            None
        }
        Err(()) => {
            debug!(source = %source_label, profile = "ambiguous", "IWAD identification");
            None
        }
    }
}

fn classify_entries(
    source_label: &str,
    wad: &Wad,
) -> Result<Vec<Entry>, ResourceError> {
    let mut namespace = Namespace::Global;
    // Namespace opened by an unnumbered start marker. IWADs nest numbered
    // ranges such as `F1_START`..`F1_END` inside it; those inner end
    // markers must not close the enclosing range.
    let mut enclosing = None;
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
            let range_start = range_marker_start(name);
            let numbered_start =
                numbered_marker_namespace(name.as_str(), "_START");
            if let Some(next) = range_start {
                namespace = next;
                enclosing = Some(next);
            } else if let Some(next) = numbered_start {
                namespace = next;
            }
            let range_end = range_marker_end(name, namespace);
            let numbered_end = numbered_marker_namespace(name.as_str(), "_END")
                == Some(namespace);
            let entry = Entry {
                name,
                original_name,
                namespace,
                is_marker: range_start.is_some()
                    || numbered_start.is_some()
                    || range_end
                    || numbered_end,
            };
            if range_end {
                namespace = Namespace::Global;
                enclosing = None;
            } else if numbered_end && enclosing != Some(namespace) {
                namespace = Namespace::Global;
            }
            Ok(entry)
        })
        .collect()
}

fn range_marker_start(name: LumpName) -> Option<Namespace> {
    match name.as_str() {
        "S_START" | "SS_START" => Some(Namespace::Sprites),
        "F_START" | "FF_START" => Some(Namespace::Flats),
        "P_START" | "PP_START" => Some(Namespace::Patches),
        "C_START" | "CC_START" => Some(Namespace::Colormaps),
        "TX_START" => Some(Namespace::Textures),
        "HI_START" => Some(Namespace::HighResolution),
        _ => None,
    }
}

fn range_marker_end(name: LumpName, namespace: Namespace) -> bool {
    matches!(
        (name.as_str(), namespace),
        ("S_END" | "SS_END", Namespace::Sprites)
            | ("F_END" | "FF_END", Namespace::Flats)
            | ("P_END" | "PP_END", Namespace::Patches)
            | ("C_END" | "CC_END", Namespace::Colormaps)
            | ("TX_END", Namespace::Textures)
            | ("HI_END", Namespace::HighResolution)
    )
}

fn numbered_marker_namespace(name: &str, suffix: &str) -> Option<Namespace> {
    let prefix = name.strip_suffix(suffix)?;
    let [family, digit] = prefix.as_bytes() else {
        return None;
    };
    if !digit.is_ascii_digit() {
        return None;
    }
    match family {
        b'S' => Some(Namespace::Sprites),
        b'F' => Some(Namespace::Flats),
        b'P' => Some(Namespace::Patches),
        b'C' => Some(Namespace::Colormaps),
        _ => None,
    }
}
