//! Classic Doom map-thing spawn appearances and blocking classification.

use crate::specials::{KeyColor, KeyItem};
use redlink_definitions::actors::WeaponType;
use redlink_definitions::{ActorDefinition, GameDefinitions};

/// Whether a static map thing is scenery or an inventory item.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DoomThingKind {
    /// Static scenery. Check the appearance separately for solidity.
    Decoration,
    /// An inventory item that can be collected.
    Pickup,
}

/// A classic pickup with an implemented inventory effect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DoomPickupKind {
    /// A pickup that adds health up to the bonus limit.
    HealthBonus,
    /// A pickup that adds armor up to the bonus limit.
    ArmorBonus,
    /// A small health pickup.
    Stimpack,
    /// A health kit pickup.
    Medikit,
    /// A soul sphere that grants bonus health.
    SoulSphere,
    /// Green armor pickup.
    GreenArmor,
    /// Blue armor pickup.
    BlueArmor,
    /// A small bullet ammunition pickup.
    BulletClip,
    /// A box of bullet ammunition.
    BulletBox,
    /// A shell ammunition pickup.
    Shells,
    /// A box of shell ammunition.
    ShellBox,
    /// A rocket ammunition pickup.
    Rocket,
    /// A box of rocket ammunition.
    RocketBox,
    /// An energy cell pickup.
    EnergyCell,
    /// A pack of energy cells.
    EnergyCellPack,
    /// A backpack that expands ammunition capacity.
    Backpack,
    /// A pickup granting temporary invulnerability.
    Invulnerability,
    /// A berserk pickup that restores health and grants the fist power.
    Berserk,
    /// A pickup granting temporary partial invisibility.
    Invisibility,
    /// A pickup granting temporary radiation protection.
    RadiationSuit,
    /// A computer map pickup.
    ComputerMap,
    /// A pickup granting temporary light amplification.
    LightAmplification,
    /// A mega sphere pickup.
    MegaSphere,
    /// A weapon pickup, identified by its weapon type.
    Weapon(WeaponType),
}

/// One picture and duration in a Doom map Thing's spawn-state cycle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DoomThingFrame {
    /// Sprite lump used for this frame.
    pub sprite_lump: &'static str,
    /// Number of level tics to show this frame.
    pub duration_tics: u8,
    /// Whether the frame is drawn at full brightness. Source: `FF_FULLBRIGHT`.
    pub bright: bool,
}

/// Classic Doom spawn appearance and spatial blocking classification.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DoomThingAppearance {
    /// First sprite lump for the thing's spawn state.
    pub sprite_lump: &'static str,
    /// Repeating spawn-state pictures; empty means the sprite is static.
    pub sprite_frames: &'static [DoomThingFrame],
    /// Whether a static sprite is drawn at full brightness.
    pub bright: bool,
    /// Whether the map thing is scenery or an inventory pickup.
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

/// Spawn geometry and idle sprite identity for a classic Doom monster.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DoomMonsterDefinition {
    /// Doom editor number identifying the map thing.
    pub type_id: u16,
    /// Four-character sprite family used by the idle spawn state.
    pub sprite: &'static str,
    /// Idle spawn-state frame letter.
    pub frame: char,
    /// Hit points used by the dynamic actor body.
    pub health: u16,
    /// Horizontal collision radius in map units.
    pub radius: u8,
    /// Vertical collision height in map units.
    pub height: u8,
}

/// How Doom places the bottom of a spawned map object vertically.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DoomThingSpawnHeight {
    /// On the containing sector's floor, plus the map thing's Z offset.
    Floor,
    /// Attached to the containing sector's ceiling by the object's height.
    Ceiling {
        /// Height in map units subtracted from the ceiling.
        object_height: u8,
    },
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
        sprite_frames: &[],
        bright: false,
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
        sprite_frames: &[],
        bright: false,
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
        sprite_frames: &[],
        bright: false,
        kind: DoomThingKind::Pickup,
        blocking: false,
        blocking_radius: 0,
        blocking_height: 0,
        spawn_height: DoomThingSpawnHeight::Floor,
    }
}

const fn with_frames(
    mut appearance: DoomThingAppearance,
    sprite_frames: &'static [DoomThingFrame],
) -> DoomThingAppearance {
    appearance.sprite_frames = sprite_frames;
    appearance
}

const fn frame(sprite_lump: &'static str, duration_tics: u8) -> DoomThingFrame {
    DoomThingFrame { sprite_lump, duration_tics, bright: false }
}

const fn bright_frame(
    sprite_lump: &'static str,
    duration_tics: u8,
) -> DoomThingFrame {
    DoomThingFrame { sprite_lump, duration_tics, bright: true }
}

const fn bright(mut appearance: DoomThingAppearance) -> DoomThingAppearance {
    appearance.bright = true;
    appearance
}

const BLUE_CARD_FRAMES: &[DoomThingFrame] =
    &[frame("BKEYA0", 10), bright_frame("BKEYB0", 10)];
const YELLOW_CARD_FRAMES: &[DoomThingFrame] =
    &[frame("YKEYA0", 10), bright_frame("YKEYB0", 10)];
const RED_CARD_FRAMES: &[DoomThingFrame] =
    &[frame("RKEYA0", 10), bright_frame("RKEYB0", 10)];
const RED_SKULL_FRAMES: &[DoomThingFrame] =
    &[frame("RSKUA0", 10), bright_frame("RSKUB0", 10)];
const YELLOW_SKULL_FRAMES: &[DoomThingFrame] =
    &[frame("YSKUA0", 10), bright_frame("YSKUB0", 10)];
const BLUE_SKULL_FRAMES: &[DoomThingFrame] =
    &[frame("BSKUA0", 10), bright_frame("BSKUB0", 10)];
const HEALTH_BONUS_FRAMES: &[DoomThingFrame] = &[
    frame("BON1A0", 6),
    frame("BON1B0", 6),
    frame("BON1C0", 6),
    frame("BON1D0", 6),
    frame("BON1C0", 6),
    frame("BON1B0", 6),
];
const ARMOR_BONUS_FRAMES: &[DoomThingFrame] = &[
    frame("BON2A0", 6),
    frame("BON2B0", 6),
    frame("BON2C0", 6),
    frame("BON2D0", 6),
    frame("BON2C0", 6),
    frame("BON2B0", 6),
];
const SOUL_SPHERE_FRAMES: &[DoomThingFrame] = &[
    bright_frame("SOULA0", 6),
    bright_frame("SOULB0", 6),
    bright_frame("SOULC0", 6),
    bright_frame("SOULD0", 6),
    bright_frame("SOULC0", 6),
    bright_frame("SOULB0", 6),
];
const GREEN_ARMOR_FRAMES: &[DoomThingFrame] =
    &[frame("ARM1A0", 6), bright_frame("ARM1B0", 7)];
const BLUE_ARMOR_FRAMES: &[DoomThingFrame] =
    &[frame("ARM2A0", 6), bright_frame("ARM2B0", 6)];
const BURNING_BARREL_FRAMES: &[DoomThingFrame] = &[
    bright_frame("FCANA0", 4),
    bright_frame("FCANB0", 4),
    bright_frame("FCANC0", 4),
];
const COMPUTER_MAP_FRAMES: &[DoomThingFrame] = &[
    bright_frame("PMAPA0", 6),
    bright_frame("PMAPB0", 6),
    bright_frame("PMAPC0", 6),
    bright_frame("PMAPD0", 6),
    bright_frame("PMAPC0", 6),
    bright_frame("PMAPB0", 6),
];
const INVISIBILITY_SPHERE_FRAMES: &[DoomThingFrame] =
    &[bright_frame("PVISA0", 6), frame("PVISB0", 6)];
const INVULNERABILITY_FRAMES: &[DoomThingFrame] = &[
    bright_frame("PINVA0", 6),
    bright_frame("PINVB0", 6),
    bright_frame("PINVC0", 6),
    bright_frame("PINVD0", 6),
];
const PARTIAL_INVISIBILITY_FRAMES: &[DoomThingFrame] = &[
    bright_frame("PINSA0", 6),
    bright_frame("PINSB0", 6),
    bright_frame("PINSC0", 6),
    bright_frame("PINSD0", 6),
];
const MEGA_SPHERE_FRAMES: &[DoomThingFrame] = &[
    bright_frame("MEGAA0", 6),
    bright_frame("MEGAB0", 6),
    bright_frame("MEGAC0", 6),
    bright_frame("MEGAD0", 6),
];
const COLUMN_5_FRAMES: &[DoomThingFrame] =
    &[frame("COL5A0", 14), frame("COL5B0", 14)];
const EYE_COLUMN_FRAMES: &[DoomThingFrame] = &[
    bright_frame("CEYEA0", 6),
    bright_frame("CEYEB0", 6),
    bright_frame("CEYEC0", 6),
    bright_frame("CEYEB0", 6),
];
const FLOOR_SKULL_FRAMES: &[DoomThingFrame] = &[
    bright_frame("FSKUA0", 6),
    bright_frame("FSKUB0", 6),
    bright_frame("FSKUC0", 6),
];
const BLUE_TORCH_FRAMES: &[DoomThingFrame] = &[
    bright_frame("TBLUA0", 4),
    bright_frame("TBLUB0", 4),
    bright_frame("TBLUC0", 4),
    bright_frame("TBLUD0", 4),
];
const GREEN_TORCH_FRAMES: &[DoomThingFrame] = &[
    bright_frame("TGRNA0", 4),
    bright_frame("TGRNB0", 4),
    bright_frame("TGRNC0", 4),
    bright_frame("TGRND0", 4),
];
const RED_TORCH_FRAMES: &[DoomThingFrame] = &[
    bright_frame("TREDA0", 4),
    bright_frame("TREDB0", 4),
    bright_frame("TREDC0", 4),
    bright_frame("TREDD0", 4),
];
const BROWN_TORCH_FRAMES: &[DoomThingFrame] = &[
    bright_frame("SMBTA0", 4),
    bright_frame("SMBTB0", 4),
    bright_frame("SMBTC0", 4),
    bright_frame("SMBTD0", 4),
];
const GREEN_TORCH_SMALL_FRAMES: &[DoomThingFrame] = &[
    bright_frame("SMGTA0", 4),
    bright_frame("SMGTB0", 4),
    bright_frame("SMGTC0", 4),
    bright_frame("SMGTD0", 4),
];
const RED_TORCH_SMALL_FRAMES: &[DoomThingFrame] = &[
    bright_frame("SMRTA0", 4),
    bright_frame("SMRTB0", 4),
    bright_frame("SMRTC0", 4),
    bright_frame("SMRTD0", 4),
];
const HANGING_GORE_FRAMES: &[DoomThingFrame] = &[
    frame("GOR1A0", 10),
    frame("GOR1B0", 15),
    frame("GOR1C0", 8),
    frame("GOR1B0", 6),
];
const POLY_OBJECT_3_FRAMES: &[DoomThingFrame] =
    &[bright_frame("POL3A0", 6), bright_frame("POL3B0", 6)];
const POLY_OBJECT_6_FRAMES: &[DoomThingFrame] =
    &[frame("POL6A0", 6), frame("POL6B0", 8)];
const TALL_TORCH_FRAMES: &[DoomThingFrame] = &[
    bright_frame("TLMPA0", 4),
    bright_frame("TLMPB0", 4),
    bright_frame("TLMPC0", 4),
    bright_frame("TLMPD0", 4),
];
const SHORT_TORCH_FRAMES: &[DoomThingFrame] = &[
    bright_frame("TLP2A0", 4),
    bright_frame("TLP2B0", 4),
    bright_frame("TLP2C0", 4),
    bright_frame("TLP2D0", 4),
];

/// Classic Doom editor numbers with a scenery or nonweapon pickup appearance.
/// Sprite names, spawn cycles, and `MF_SOLID` classification follow Doom 1.10
/// `info.c`.
const APPEARANCES: &[(u16, DoomThingAppearance)] = &[
    (5, with_frames(pickup("BKEYA0"), BLUE_CARD_FRAMES)),
    (6, with_frames(pickup("YKEYA0"), YELLOW_CARD_FRAMES)),
    (8, pickup("BPAKA0")),
    (10, decoration("PLAYW0", false)),
    (12, decoration("PLAYW0", false)),
    (13, with_frames(pickup("RKEYA0"), RED_CARD_FRAMES)),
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
    (26, with_frames(decoration("POL6A0", true), POLY_OBJECT_6_FRAMES)),
    (27, decoration("POL4A0", true)),
    (28, decoration("POL2A0", true)),
    (29, with_frames(decoration("POL3A0", true), POLY_OBJECT_3_FRAMES)),
    (30, decoration("COL1A0", true)),
    (31, decoration("COL2A0", true)),
    (32, decoration("COL3A0", true)),
    (33, decoration("COL4A0", true)),
    (34, bright(decoration("CANDA0", false))),
    (35, bright(decoration("CBRAA0", true))),
    (36, with_frames(decoration("COL5A0", true), COLUMN_5_FRAMES)),
    (37, decoration("COL6A0", true)),
    (38, with_frames(pickup("RSKUA0"), RED_SKULL_FRAMES)),
    (39, with_frames(pickup("YSKUA0"), YELLOW_SKULL_FRAMES)),
    (40, with_frames(pickup("BSKUA0"), BLUE_SKULL_FRAMES)),
    (41, with_frames(decoration("CEYEA0", true), EYE_COLUMN_FRAMES)),
    (42, with_frames(decoration("FSKUA0", true), FLOOR_SKULL_FRAMES)),
    (43, decoration("TRE1A0", true)),
    (44, with_frames(decoration("TBLUA0", true), BLUE_TORCH_FRAMES)),
    (45, with_frames(decoration("TGRNA0", true), GREEN_TORCH_FRAMES)),
    (46, with_frames(decoration("TREDA0", true), RED_TORCH_FRAMES)),
    (47, decoration("SMITA0", true)),
    (48, decoration("ELECA0", true)),
    (
        49,
        with_frames(
            ceiling_decoration("GOR1A0", true, 68),
            HANGING_GORE_FRAMES,
        ),
    ),
    (50, ceiling_decoration("GOR2A0", true, 84)),
    (51, ceiling_decoration("GOR3A0", true, 84)),
    (52, ceiling_decoration("GOR4A0", true, 68)),
    (53, ceiling_decoration("GOR5A0", true, 52)),
    (54, decoration_with_size("TRE2A0", true, 32, 16)),
    (55, with_frames(decoration("SMBTA0", true), BROWN_TORCH_FRAMES)),
    (56, with_frames(decoration("SMGTA0", true), GREEN_TORCH_SMALL_FRAMES)),
    (57, with_frames(decoration("SMRTA0", true), RED_TORCH_SMALL_FRAMES)),
    (59, ceiling_decoration("GOR2A0", false, 84)),
    (60, ceiling_decoration("GOR4A0", false, 68)),
    (61, ceiling_decoration("GOR3A0", false, 52)),
    (62, ceiling_decoration("GOR5A0", false, 52)),
    (
        63,
        with_frames(
            ceiling_decoration("GOR1A0", false, 68),
            HANGING_GORE_FRAMES,
        ),
    ),
    (70, with_frames(decoration("FCANA0", true), BURNING_BARREL_FRAMES)),
    (73, ceiling_decoration("HDB1A0", true, 88)),
    (74, ceiling_decoration("HDB2A0", true, 88)),
    (75, ceiling_decoration("HDB3A0", true, 64)),
    (76, ceiling_decoration("HDB4A0", true, 64)),
    (77, ceiling_decoration("HDB5A0", true, 64)),
    (78, ceiling_decoration("HDB6A0", true, 64)),
    (79, decoration("POB1A0", false)),
    (80, decoration("POB2A0", false)),
    (82, pickup("SGN2A0")),
    (83, with_frames(pickup("MEGAA0"), MEGA_SPHERE_FRAMES)),
    (85, with_frames(decoration("TLMPA0", true), TALL_TORCH_FRAMES)),
    (86, with_frames(decoration("TLP2A0", true), SHORT_TORCH_FRAMES)),
    (2001, pickup("SHOTA0")),
    (2002, pickup("MGUNA0")),
    (2003, pickup("LAUNA0")),
    (2004, pickup("PLASA0")),
    (2005, pickup("CSAWA0")),
    (2006, pickup("BFUGA0")),
    (2007, pickup("CLIPA0")),
    (2008, pickup("SHELA0")),
    (2010, pickup("ROCKA0")),
    (2011, pickup("STIMA0")),
    (2012, pickup("MEDIA0")),
    (2013, with_frames(pickup("SOULA0"), SOUL_SPHERE_FRAMES)),
    (2014, with_frames(pickup("BON1A0"), HEALTH_BONUS_FRAMES)),
    (2015, with_frames(pickup("BON2A0"), ARMOR_BONUS_FRAMES)),
    (2018, with_frames(pickup("ARM1A0"), GREEN_ARMOR_FRAMES)),
    (2019, with_frames(pickup("ARM2A0"), BLUE_ARMOR_FRAMES)),
    (2022, with_frames(pickup("PINVA0"), INVULNERABILITY_FRAMES)),
    (2023, bright(pickup("PSTRA0"))),
    (2024, with_frames(pickup("PINSA0"), PARTIAL_INVISIBILITY_FRAMES)),
    (2025, bright(pickup("SUITA0"))),
    (2026, with_frames(pickup("PMAPA0"), COMPUTER_MAP_FRAMES)),
    (2028, bright(decoration("COLUA0", true))),
    (2045, with_frames(pickup("PVISA0"), INVISIBILITY_SPHERE_FRAMES)),
    (2046, pickup("BROKA0")),
    (2047, pickup("CELLA0")),
    (2048, pickup("AMMOA0")),
    (2049, pickup("SBOXA0")),
];

/// Returns the classic scenery or pickup appearance for a map thing.
///
/// The lookup applies to every classic Doom map. Other map formats keep their
/// source type identifiers until a format-specific definition API is added.
///
/// ```
/// use redlink_engine::{DoomPickupKind, DoomThingKind};
/// use redlink_engine::{doom_monster_definition, doom_pickup_kind, doom_thing_appearance};
///
/// let stimpack = doom_thing_appearance(2011).ok_or("no stimpack")?;
/// assert_eq!((stimpack.sprite_lump, stimpack.kind), ("STIMA0", DoomThingKind::Pickup));
/// assert_eq!(doom_pickup_kind(2011), Some(DoomPickupKind::Stimpack));
///
/// // Monsters have their own lookup.
/// assert!(doom_thing_appearance(3001).is_none());
/// let imp = doom_monster_definition(3001).ok_or("no imp")?;
/// assert_eq!((imp.sprite, imp.health), ("TROO", 60));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use]
pub fn doom_thing_appearance(type_id: u16) -> Option<DoomThingAppearance> {
    APPEARANCES
        .iter()
        .find_map(|(id, appearance)| (*id == type_id).then_some(*appearance))
}

/// Returns the classic Doom monster definition for an editor number.
/// See the [example](doom_thing_appearance).
#[must_use]
pub fn doom_monster_definition(type_id: u16) -> Option<DoomMonsterDefinition> {
    GameDefinitions::builtin()
        .map_actor(type_id)
        .and_then(|actor| monster_from_actor(type_id, actor))
}

fn monster_from_actor(
    type_id: u16,
    actor: &ActorDefinition,
) -> Option<DoomMonsterDefinition> {
    let game = GameDefinitions::builtin();
    let spawn = game.state(game.first_states(actor.class).spawn)?;
    Some(DoomMonsterDefinition {
        type_id,
        sprite: game.sprite(spawn.sprite)?,
        frame: spawn.frame_letter()?,
        health: actor.health as u16,
        radius: actor.radius as u8,
        height: actor.height as u8,
    })
}

/// The item or decoration that map things of an editor number are. See
/// [`GameDefinitions::static_thing`].
pub(crate) fn static_thing(type_id: u16) -> Option<&'static ActorDefinition> {
    GameDefinitions::builtin().static_thing(type_id)
}

/// The sprite of the item that an editor number places, by which the original
/// tells items apart. Source: `P_TouchSpecialThing`.
fn item_sprite(type_id: u16) -> Option<&'static str> {
    let game = GameDefinitions::builtin();
    let item = static_thing(type_id).filter(|thing| thing.flags.special)?;
    game.sprite(game.state(item.states.spawn)?.sprite)
}

/// What touching the item of an editor number gives; `None` for keys and for
/// what is no item. See the [example](doom_thing_appearance).
#[must_use]
pub fn doom_pickup_kind(type_id: u16) -> Option<DoomPickupKind> {
    Some(match item_sprite(type_id)? {
        "ARM1" => DoomPickupKind::GreenArmor,
        "ARM2" => DoomPickupKind::BlueArmor,
        "BON1" => DoomPickupKind::HealthBonus,
        "BON2" => DoomPickupKind::ArmorBonus,
        "SOUL" => DoomPickupKind::SoulSphere,
        "MEGA" => DoomPickupKind::MegaSphere,
        "STIM" => DoomPickupKind::Stimpack,
        "MEDI" => DoomPickupKind::Medikit,
        "PINV" => DoomPickupKind::Invulnerability,
        "PSTR" => DoomPickupKind::Berserk,
        "PINS" => DoomPickupKind::Invisibility,
        "SUIT" => DoomPickupKind::RadiationSuit,
        "PMAP" => DoomPickupKind::ComputerMap,
        "PVIS" => DoomPickupKind::LightAmplification,
        "CLIP" => DoomPickupKind::BulletClip,
        "AMMO" => DoomPickupKind::BulletBox,
        "ROCK" => DoomPickupKind::Rocket,
        "BROK" => DoomPickupKind::RocketBox,
        "CELL" => DoomPickupKind::EnergyCell,
        "CELP" => DoomPickupKind::EnergyCellPack,
        "SHEL" => DoomPickupKind::Shells,
        "SBOX" => DoomPickupKind::ShellBox,
        "BPAK" => DoomPickupKind::Backpack,
        "BFUG" => DoomPickupKind::Weapon(WeaponType::Bfg9000),
        "MGUN" => DoomPickupKind::Weapon(WeaponType::Chaingun),
        "CSAW" => DoomPickupKind::Weapon(WeaponType::Chainsaw),
        "LAUN" => DoomPickupKind::Weapon(WeaponType::RocketLauncher),
        "PLAS" => DoomPickupKind::Weapon(WeaponType::PlasmaRifle),
        "SHOT" => DoomPickupKind::Weapon(WeaponType::Shotgun),
        "SGN2" => DoomPickupKind::Weapon(WeaponType::SuperShotgun),
        _ => return None,
    })
}

/// The key that an editor number places. Source: `P_TouchSpecialThing`.
pub(crate) fn key_kind(type_id: u16) -> Option<(KeyColor, KeyItem)> {
    Some(match item_sprite(type_id)? {
        "BKEY" => (KeyColor::Blue, KeyItem::Card),
        "YKEY" => (KeyColor::Yellow, KeyItem::Card),
        "RKEY" => (KeyColor::Red, KeyItem::Card),
        "BSKU" => (KeyColor::Blue, KeyItem::Skull),
        "YSKU" => (KeyColor::Yellow, KeyItem::Skull),
        "RSKU" => (KeyColor::Red, KeyItem::Skull),
        _ => return None,
    })
}

#[cfg(test)]
mod tests;
