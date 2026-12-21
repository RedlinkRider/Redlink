//! Sound effects, their lumps and their priority groups.

/// Semantic sound effects emitted by gameplay.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SoundEffect {
    /// Pistol attack sound.
    Pistol,
    /// Shotgun attack sound.
    Shotgun,
    /// SuperShotgun attack sound.
    SuperShotgun,
    /// Rocket attack sound.
    Rocket,
    /// Plasma attack sound.
    Plasma,
    /// Punch attack sound.
    Punch,
    /// SawHit attack sound.
    SawHit,
    /// SawMiss attack sound.
    SawMiss,
    /// BFG charge sound.
    BfgWindup,
    /// Super shotgun opening sound.
    SuperShotgunOpen,
    /// Super shotgun loading sound.
    SuperShotgunLoad,
    /// Super shotgun closing sound.
    SuperShotgunClose,
    /// Chainsaw raise sound.
    SawRaise,
    /// Chainsaw ready sound.
    SawIdle,
    /// Actor sight, pain, or death sound identified by its classic lump name.
    Monster(&'static str),
    /// Regular item, key or dropped-item pickup sound.
    ItemPickup,
    /// Weapon pickup sound.
    WeaponPickup,
    /// Power-up pickup sound.
    PowerPickup,
    /// Teleporter activation.
    Teleport,
    /// Switch press or reset sound.
    Switch,
    /// Exit switch press sound.
    ExitSwitch,
    /// Door opening sound.
    DoorOpen,
    /// Door closing sound.
    DoorClose,
    /// Blazing door opening sound.
    BlazingDoorOpen,
    /// Blazing door closing sound.
    BlazingDoorClose,
    /// Stone floor or ceiling moving sound.
    StoneMove,
    /// Platform starting or reversing sound.
    PlatformStart,
    /// Floor, platform, or silent crusher reaching its destination.
    PlatformStop,
    /// Player pain sound.
    PlayerPain,
    /// Player death sound.
    PlayerDeath,
    /// Player death sound for a death below minus 50 health in a commercial
    /// game, which Doom and its sequels play as `DSPDIEHI`.
    PlayerDeathHigh,
    /// Barrel explosion and intermission tally completion sound.
    Explosion,
    /// Shotgun cock and intermission advance sound.
    ShotgunCock,
    /// Failed use against a solid wall.
    NoWay,
    /// Player grunt on locked use or a hard landing.
    Grunt,
}

/// Which sound keeps a channel when every channel is busy, most important
/// first.
///
/// These groups are Redlink's own; the classic per-sound priority numbers
/// are not used. A sound may take the channel of a sound in its own or a
/// less important group, the oldest first.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum SoundPriority {
    /// Menu, intermission and finale sounds, which never give way to play.
    Interface,
    /// The player's own weapons, pain, death and feedback.
    Player,
    /// Monsters, missiles, explosions, teleports, doors and switches.
    Event,
    /// Moving floors, ceilings and lifts.
    Ambient,
}

impl SoundEffect {
    /// The priority group this effect plays at during play.
    ///
    /// ```
    /// use redlink_definitions::{SoundEffect, SoundPriority};
    /// assert_eq!(SoundEffect::Pistol.priority(), SoundPriority::Player);
    /// assert!(SoundPriority::Player < SoundPriority::Ambient);
    /// ```
    #[must_use]
    pub const fn priority(self) -> SoundPriority {
        match self {
            Self::Pistol
            | Self::Shotgun
            | Self::SuperShotgun
            | Self::Rocket
            | Self::Plasma
            | Self::Punch
            | Self::SawHit
            | Self::SawMiss
            | Self::BfgWindup
            | Self::SuperShotgunOpen
            | Self::SuperShotgunLoad
            | Self::SuperShotgunClose
            | Self::SawRaise
            | Self::SawIdle
            | Self::PlayerPain
            | Self::PlayerDeath
            | Self::PlayerDeathHigh
            | Self::NoWay
            | Self::Grunt
            | Self::ItemPickup
            | Self::WeaponPickup
            | Self::PowerPickup => SoundPriority::Player,
            Self::Monster(_)
            | Self::Teleport
            | Self::Switch
            | Self::ExitSwitch
            | Self::DoorOpen
            | Self::DoorClose
            | Self::BlazingDoorOpen
            | Self::BlazingDoorClose
            | Self::Explosion
            | Self::ShotgunCock => SoundPriority::Event,
            Self::StoneMove | Self::PlatformStart | Self::PlatformStop => {
                SoundPriority::Ambient
            }
        }
    }

    /// Classic global WAD lump for this digital effect.
    ///
    /// ```
    /// use redlink_definitions::SoundEffect;
    /// assert_eq!(SoundEffect::Pistol.digital_lump(), "DSPISTOL");
    /// ```
    #[must_use]
    pub const fn digital_lump(self) -> &'static str {
        match self {
            Self::Pistol => "DSPISTOL",
            Self::Shotgun => "DSSHOTGN",
            Self::SuperShotgun => "DSDSHTGN",
            Self::Rocket => "DSRLAUNC",
            Self::Plasma => "DSPLASMA",
            Self::Punch => "DSPUNCH",
            Self::SawHit => "DSSAWHIT",
            Self::SawMiss => "DSSAWFUL",
            Self::BfgWindup => "DSBFG",
            Self::SuperShotgunOpen => "DSDBOPN",
            Self::SuperShotgunLoad => "DSDBLOAD",
            Self::SuperShotgunClose => "DSDBCLS",
            Self::SawRaise => "DSSAWUP",
            Self::SawIdle => "DSSAWIDL",
            Self::Monster(lump) => lump,
            Self::Switch => "DSSWTCHN",
            Self::ExitSwitch => "DSSWTCHX",
            Self::DoorOpen => "DSDOROPN",
            Self::DoorClose => "DSDORCLS",
            Self::BlazingDoorOpen => "DSBDOPN",
            Self::BlazingDoorClose => "DSBDCLS",
            Self::StoneMove => "DSSTNMOV",
            Self::PlatformStart => "DSPSTART",
            Self::PlatformStop => "DSPSTOP",
            Self::PlayerPain => "DSPLPAIN",
            Self::PlayerDeath => "DSPLDETH",
            Self::PlayerDeathHigh => "DSPDIEHI",
            Self::Explosion => "DSBAREXP",
            Self::ShotgunCock => "DSSGCOCK",
            Self::NoWay => "DSNOWAY",
            Self::Grunt => "DSOOF",
            Self::ItemPickup => "DSITEMUP",
            Self::WeaponPickup => "DSWPNUP",
            Self::PowerPickup => "DSGETPOW",
            Self::Teleport => "DSTELEPT",
        }
    }
}
