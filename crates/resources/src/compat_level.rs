//! Choosing the compatibility level a WAD's maps were made for.

use std::borrow::Cow;

use crustywad::Wad;
use redlink_definitions::{
    CompatLevel, CompatOption, CompatOptions, CompatibilityStandard,
    is_boom_line_special, is_boom_sector_special,
};
use tracing::{info, warn};

use crate::dehacked::Patch;
use crate::{Executable, MountId, ResourceId, ResourceStore};

/// Lumps found only in map formats that store lines and sectors differently.
const OTHER_FORMAT_LUMPS: [&str; 3] = ["BEHAVIOR", "TEXTMAP", "LEAFS"];

/// Record sizes of the classic `LINEDEFS` and `SECTORS` lumps, and where the
/// special number starts in each.
const LINEDEF_SIZE: usize = 14;
const LINEDEF_SPECIAL: usize = 6;
const SECTOR_SIZE: usize = 26;
const SECTOR_SPECIAL: usize = 22;

/// The greatest value of `friend_distance`. Source: MBF's `defaults`.
const MAX_FRIEND_DISTANCE: u16 = 999;

/// The first record in a WAD whose special exists only from Boom on.
struct BoomSpecial {
    map: String,
    record: &'static str,
    index: usize,
    special: i32,
}

impl ResourceStore {
    /// The compatibility level the map at marker `map` was made for.
    ///
    /// The level belongs to the whole WAD, so its maps never differ:
    ///
    /// 1. The base IWAD is Doom 1.9.
    /// 2. The WAD's own `COMPLVL` lump names the level, or else the
    ///    [`GAMECONF`](Self::game_conf) lumps the game launched with do. If the
    ///    WAD has both itself, the newer level counts.
    /// 3. Its own `DEHACKED` lump [shows](Patch::standard) that it needs MBF21
    ///    or ID24.
    /// 4. Any line or sector special in its maps that exists only from Boom
    ///    on gives Boom.
    /// 5. Everything else is Doom 1.9.
    ///
    /// ```
    /// use redlink_definitions::CompatLevel;
    /// use redlink_resources::{LumpName, ResourceStore};
    ///
    /// fn is_boom(store: &ResourceStore, name: LumpName) -> bool {
    ///     store
    ///         .find_map(name)
    ///         .is_some_and(|map| store.compat_level(map) == CompatLevel::Boom)
    /// }
    /// ```
    #[must_use]
    pub fn compat_level(&self, map: ResourceId) -> CompatLevel {
        let mount = map.mount();
        let Some(wad) = self.wad(mount) else {
            return CompatLevel::Doom19;
        };
        if self.is_base_iwad(mount) {
            return CompatLevel::Doom19;
        }
        if let Some(level) = self.declared_level(mount) {
            return level;
        }
        if let Some(level) = self.patch_level(mount) {
            info!(
                wad = self.mount_source(mount),
                ?level,
                "using the rules that this WAD's patch needs"
            );
            return level;
        }
        let Some(found) = first_boom_special(wad) else {
            return CompatLevel::Doom19;
        };
        info!(
            wad = self.mount_source(mount),
            map = found.map,
            record = found.record,
            index = found.index,
            special = found.special,
            "using Boom rules for this WAD, which has a Boom special"
        );
        CompatLevel::Boom
    }

    /// What the `OPTIONS` lump says in the WAD of the map at marker `map`, and
    /// whether that WAD leaves its level open. The options of
    /// [`GAMECONF`](Self::game_conf) lumps count too, for every WAD but the
    /// base IWAD; the lump can change them again.
    ///
    /// Each line holds a name and a value, 0 or 1 for all but
    /// `friend_distance`. Lines that start with
    /// neither a letter nor a digit are comments. Entries that Redlink has no
    /// rule for, such as the colors of the automap, are left out.
    /// Source: MBF's `M_LoadOptions`.
    ///
    /// ```
    /// use redlink_definitions::{CompatLevel, CompatibilityProfile, GameFamily};
    /// use redlink_resources::{ResourceId, ResourceStore};
    ///
    /// fn profile(store: &ResourceStore, map: ResourceId) -> CompatibilityProfile {
    ///     CompatibilityProfile::new(GameFamily::Doom, store.compat_level(map))
    ///         .with_options(store.compat_options(map))
    /// }
    /// ```
    #[must_use]
    pub fn compat_options(&self, map: ResourceId) -> CompatOptions {
        let mount = map.mount();
        let mut options = CompatOptions::default();
        let mut text = String::new();
        if !self.is_base_iwad(mount) {
            if self.declared_level(mount).is_none() {
                options = options.with_open_level();
            }
            text.push_str(&self.game_conf.options);
            text.push('\n');
        }
        if let Some(own) = self.own_text(mount, "OPTIONS") {
            text.push_str(&own);
        }
        let mut names = Vec::new();
        for (name, option, on) in text.lines().filter_map(parse_option) {
            options = options.with(option, on);
            names.push(format!("{name}={}", u8::from(on)));
        }
        if let Some(distance) =
            text.lines().filter_map(friend_distance).next_back()
        {
            options = options.with_friend_distance(distance);
            names.push(format!("{FRIEND_DISTANCE}={distance}"));
        }
        if !names.is_empty() {
            info!(
                wad = self.mount_source(mount),
                options = names.join(" "),
                "rules set by OPTIONS or GAMECONF, which count from Boom's level on"
            );
        }
        options
    }

    /// The text of the last lump called `name` in one WAD.
    pub(crate) fn own_text(
        &self,
        mount: MountId,
        name: &str,
    ) -> Option<Cow<'_, str>> {
        let lump = self
            .mount_entries(mount)?
            .filter(|&id| {
                self.info(id).is_some_and(|info| info.name.as_str() == name)
            })
            .last()?;
        Some(String::from_utf8_lossy(self.bytes(lump).ok()?))
    }

    /// The level that the WAD's own `DEHACKED` lump needs, if it shows one.
    fn patch_level(&self, mount: MountId) -> Option<CompatLevel> {
        let patch = self.own_text(mount, "DEHACKED")?;
        match Patch::read(patch.as_bytes()).standard()? {
            CompatibilityStandard::Id24 => Some(CompatLevel::Id24),
            CompatibilityStandard::Mbf21 => Some(CompatLevel::Mbf21),
            _ => None,
        }
    }

    /// The level that an add-on's own `COMPLVL` lump names, or else the
    /// `GAMECONF` lumps of the launch. If the WAD has both, the newer counts.
    pub(crate) fn declared_level(&self, mount: MountId) -> Option<CompatLevel> {
        let own = self.complvl(mount);
        let asked = self.game_conf.executable.map(Executable::level);
        let (Some(level), Some(newer)) = (own, asked) else {
            return own.or(asked);
        };
        let counts = self.own_text(mount, "GAMECONF").is_some()
            && newer.standard().includes(level.standard());
        Some(if counts { newer } else { level })
    }

    /// The level named by the WAD's own `COMPLVL` lump, if it is a known one.
    fn complvl(&self, mount: MountId) -> Option<CompatLevel> {
        let text = self.own_text(mount, "COMPLVL")?;
        let wad = self.mount_source(mount);
        let name = text.trim().to_ascii_lowercase();
        let level = match name.as_str() {
            "vanilla" => CompatLevel::Doom19,
            "boom" => CompatLevel::Boom,
            "mbf" => CompatLevel::Mbf,
            "mbf21" => CompatLevel::Mbf21,
            _ => {
                warn!(wad, name, "ignoring an unknown COMPLVL level");
                return None;
            }
        };
        info!(wad, ?level, "compatibility level set by COMPLVL");
        Some(level)
    }
}

/// The one option that is a number of map units.
const FRIEND_DISTANCE: &str = "friend_distance";

fn friend_distance(line: &str) -> Option<u16> {
    let mut words = line.split_whitespace();
    let named = words.next()?.eq_ignore_ascii_case(FRIEND_DISTANCE);
    words.next()?.parse().ok().filter(|&it| named && it <= MAX_FRIEND_DISTANCE)
}

/// The option that a line of an `OPTIONS` lump sets, with its name.
fn parse_option(line: &str) -> Option<(&str, CompatOption, bool)> {
    let mut words = line.split_whitespace();
    let name = words.next()?;
    let on = match words.next()? {
        "0" => false,
        "1" => true,
        _ => return None,
    };
    Some((name, CompatOption::from_name(name)?, on))
}

/// Searches the WAD's classic-format maps in directory order.
fn first_boom_special(wad: &Wad) -> Option<BoomSpecial> {
    wad.map_groups().into_iter().find_map(|group| {
        let lump = |name: &str| {
            group.data_indices.iter().copied().find(|&index| {
                wad.lump(index).is_some_and(|lump| lump.name() == name)
            })
        };
        if OTHER_FORMAT_LUMPS.iter().any(|name| lump(name).is_some()) {
            return None;
        }
        let bytes = |name| {
            lump(name).and_then(|index| wad.lump_bytes(index)).unwrap_or(&[])
        };
        let line = specials(bytes("LINEDEFS"), LINEDEF_SIZE, LINEDEF_SPECIAL)
            .find(|&(_, special)| is_boom_line_special(special))
            .map(|found| ("linedef", found));
        let sector = || {
            specials(bytes("SECTORS"), SECTOR_SIZE, SECTOR_SPECIAL)
                .find(|&(_, special)| is_boom_sector_special(special))
                .map(|found| ("sector", found))
        };
        let (record, (index, special)) = line.or_else(sector)?;
        Some(BoomSpecial { map: group.name.clone(), record, index, special })
    })
}

/// The special number of each record, with the record's index.
fn specials(
    lump: &[u8],
    size: usize,
    offset: usize,
) -> impl Iterator<Item = (usize, i32)> + '_ {
    lump.chunks_exact(size).enumerate().filter_map(move |(index, record)| {
        let bytes = record.get(offset..)?.first_chunk::<2>()?;
        Some((index, i32::from(u16::from_le_bytes(*bytes))))
    })
}
