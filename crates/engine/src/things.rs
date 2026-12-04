//! Classic Doom map-thing spawn appearances and blocking classification.

/// Whether a static map thing is scenery or an inventory item.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DoomThingKind {
    Decoration,
    Pickup,
}

/// A classic nonweapon pickup with an implemented inventory effect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DoomPickupKind {
    HealthBonus,
    ArmorBonus,
    Stimpack,
    Medikit,
    SoulSphere,
    GreenArmor,
    BlueArmor,
    BulletClip,
    BulletBox,
    Shells,
    ShellBox,
    Rocket,
    RocketBox,
    EnergyCell,
    EnergyCellPack,
    Backpack,
}

/// Classic Doom spawn appearance and spatial blocking classification.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DoomThingAppearance {
    /// First sprite lump for the thing's spawn state.
    pub sprite_lump: &'static str,
    pub kind: DoomThingKind,
    /// Whether Doom's map-object definition has `MF_SOLID`.
    pub blocking: bool,
    /// Horizontal collision radius in map units when blocking.
    pub blocking_radius: u8,
    /// Vertical collision height in map units when blocking.
    pub blocking_height: u8,
    /// Vertical origin rule used when Doom spawns the map object.
    pub spawn_height: DoomThingSpawnHeight,
}

/// How Doom places the bottom of a spawned map object vertically.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DoomThingSpawnHeight {
    /// On the containing sector's floor, plus the map thing's Z offset.
    Floor,
    /// Attached to the containing sector's ceiling by the object's height.
    Ceiling { object_height: u8 },
}

const fn decoration(
    sprite_lump: &'static str,
    blocking: bool,
) -> DoomThingAppearance {
    decoration_with_size(sprite_lump, blocking, 16, 16)
}

const fn decoration_with_size(
    sprite_lump: &'static str,
    blocking: bool,
    blocking_radius: u8,
    blocking_height: u8,
) -> DoomThingAppearance {
    DoomThingAppearance {
        sprite_lump,
        kind: DoomThingKind::Decoration,
        blocking,
        blocking_radius: if blocking { blocking_radius } else { 0 },
        blocking_height: if blocking { blocking_height } else { 0 },
        spawn_height: DoomThingSpawnHeight::Floor,
    }
}

const fn ceiling_decoration(
    sprite_lump: &'static str,
    blocking: bool,
    object_height: u8,
) -> DoomThingAppearance {
    DoomThingAppearance {
        sprite_lump,
        kind: DoomThingKind::Decoration,
        blocking,
        blocking_radius: if blocking { 16 } else { 0 },
        blocking_height: if blocking { object_height } else { 0 },
        spawn_height: DoomThingSpawnHeight::Ceiling { object_height },
    }
}

const fn pickup(sprite_lump: &'static str) -> DoomThingAppearance {
    DoomThingAppearance {
        sprite_lump,
        kind: DoomThingKind::Pickup,
        blocking: false,
        blocking_radius: 0,
        blocking_height: 0,
        spawn_height: DoomThingSpawnHeight::Floor,
    }
}

/// Classic Doom editor numbers with a static scenery or nonweapon pickup
/// appearance. Sprite names and `MF_SOLID` classification follow Doom 1.10
/// `info.c`; spawned state animation and actor rotation remain separate work.
/// TODO: Add weapon pickup and moving actor definitions when their state,
/// interaction, and directional-sprite consumers are implemented.
const APPEARANCES: &[(u16, DoomThingAppearance)] = &[
    (5, pickup("BKEYA0")),
    (6, pickup("YKEYA0")),
    (8, pickup("BPAKA0")),
    (10, decoration("PLAYW0", false)),
    (12, decoration("PLAYW0", false)),
    (13, pickup("RKEYA0")),
    (15, decoration("PLAYN0", false)),
    (17, pickup("CELPA0")),
    (18, decoration("POSSL0", false)),
    (19, decoration("SPOSL0", false)),
    (20, decoration("TROOM0", false)),
    (21, decoration("SARGN0", false)),
    (22, decoration("HEADL0", false)),
    (23, decoration("SKULK0", false)),
    (24, decoration("POL5A0", false)),
    (25, decoration("POL1A0", true)),
    (26, decoration("POL6A0", true)),
    (27, decoration("POL4A0", true)),
    (28, decoration("POL2A0", true)),
    (29, decoration("POL3A0", true)),
    (30, decoration("COL1A0", true)),
    (31, decoration("COL2A0", true)),
    (32, decoration("COL3A0", true)),
    (33, decoration("COL4A0", true)),
    (34, decoration("CANDA0", false)),
    (35, decoration("CBRAA0", true)),
    (36, decoration("COL5A0", true)),
    (37, decoration("COL6A0", true)),
    (38, pickup("RSKUA0")),
    (39, pickup("YSKUA0")),
    (40, pickup("BSKUA0")),
    (41, decoration("CEYEA0", true)),
    (42, decoration("FSKUA0", true)),
    (43, decoration("TRE1A0", true)),
    (44, decoration("TBLUA0", true)),
    (45, decoration("TGRNA0", true)),
    (46, decoration("TREDA0", true)),
    (47, decoration("SMITA0", true)),
    (48, decoration("ELECA0", true)),
    (49, ceiling_decoration("GOR1A0", true, 68)),
    (50, ceiling_decoration("GOR2A0", true, 84)),
    (51, ceiling_decoration("GOR3A0", true, 84)),
    (52, ceiling_decoration("GOR4A0", true, 68)),
    (53, ceiling_decoration("GOR5A0", true, 52)),
    (54, decoration_with_size("TRE2A0", true, 32, 16)),
    (55, decoration("SMBTA0", true)),
    (56, decoration("SMGTA0", true)),
    (57, decoration("SMRTA0", true)),
    (59, ceiling_decoration("GOR2A0", false, 84)),
    (60, ceiling_decoration("GOR4A0", false, 68)),
    (61, ceiling_decoration("GOR3A0", false, 52)),
    (62, ceiling_decoration("GOR5A0", false, 52)),
    (63, ceiling_decoration("GOR1A0", false, 68)),
    (70, decoration("FCANA0", true)),
    (73, ceiling_decoration("HDB1A0", true, 88)),
    (74, ceiling_decoration("HDB2A0", true, 88)),
    (75, ceiling_decoration("HDB3A0", true, 64)),
    (76, ceiling_decoration("HDB4A0", true, 64)),
    (77, ceiling_decoration("HDB5A0", true, 64)),
    (78, ceiling_decoration("HDB6A0", true, 64)),
    (79, decoration("POB1A0", false)),
    (80, decoration("POB2A0", false)),
    (85, decoration("TLMPA0", true)),
    (86, decoration("TLP2A0", true)),
    (2007, pickup("CLIPA0")),
    (2008, pickup("SHELA0")),
    (2010, pickup("ROCKA0")),
    (2011, pickup("STIMA0")),
    (2012, pickup("MEDIA0")),
    (2013, pickup("SOULA0")),
    (2014, pickup("BON1A0")),
    (2015, pickup("BON2A0")),
    (2018, pickup("ARM1A0")),
    (2019, pickup("ARM2A0")),
    (2023, pickup("PSTRA0")),
    (2025, pickup("SUITA0")),
    (2026, pickup("PMAPA0")),
    (2028, decoration("COLUA0", true)),
    (2035, decoration_with_size("BAR1A0", true, 10, 42)),
    (2045, pickup("PVISA0")),
    (2046, pickup("BROKA0")),
    (2047, pickup("CELLA0")),
    (2048, pickup("AMMOA0")),
    (2049, pickup("SBOXA0")),
];

/// Returns the classic static appearance for a Doom map thing.
///
/// The lookup applies to every classic Doom map. Other map formats keep their
/// source type identifiers until a format-specific definition API is added.
#[must_use]
pub fn doom_thing_appearance(type_id: u16) -> Option<DoomThingAppearance> {
    APPEARANCES
        .iter()
        .find_map(|(id, appearance)| (*id == type_id).then_some(*appearance))
}

/// Returns the nonweapon pickup effect currently supported for a DoomEdNum.
/// Unimplemented powerups and map-specific effects remain present in the
/// level and source map until their effect consumers exist.
#[must_use]
pub fn doom_pickup_kind(type_id: u16) -> Option<DoomPickupKind> {
    Some(match type_id {
        8 => DoomPickupKind::Backpack,
        17 => DoomPickupKind::EnergyCellPack,
        2007 => DoomPickupKind::BulletClip,
        2008 => DoomPickupKind::Shells,
        2010 => DoomPickupKind::Rocket,
        2011 => DoomPickupKind::Stimpack,
        2012 => DoomPickupKind::Medikit,
        2013 => DoomPickupKind::SoulSphere,
        2014 => DoomPickupKind::HealthBonus,
        2015 => DoomPickupKind::ArmorBonus,
        2018 => DoomPickupKind::GreenArmor,
        2019 => DoomPickupKind::BlueArmor,
        2047 => DoomPickupKind::EnergyCell,
        2046 => DoomPickupKind::RocketBox,
        2048 => DoomPickupKind::BulletBox,
        2049 => DoomPickupKind::ShellBox,
        _ => return None,
    })
}

#[cfg(test)]
mod tests;
