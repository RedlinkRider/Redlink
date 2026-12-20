/// Semantic sound effects emitted by gameplay.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SoundEffect {
    /// Pistol attack cue.
    Pistol,
    /// Shotgun attack cue.
    Shotgun,
    /// SuperShotgun attack cue.
    SuperShotgun,
    /// Rocket attack cue.
    Rocket,
    /// Plasma attack cue.
    Plasma,
    /// Punch attack cue.
    Punch,
    /// SawHit attack cue.
    SawHit,
    /// SawMiss attack cue.
    SawMiss,
    /// BFG charge cue.
    BfgWindup,
    /// Super shotgun opening cue.
    SuperShotgunOpen,
    /// Super shotgun loading cue.
    SuperShotgunLoad,
    /// Super shotgun closing cue.
    SuperShotgunClose,
    /// Chainsaw raise cue.
    SawRaise,
    /// Chainsaw ready cue.
    SawIdle,
    /// Actor sight, pain, or death sound identified by its classic lump name.
    Monster(&'static str),
    /// Regular item, key or dropped-item pickup cue.
    ItemPickup,
    /// Weapon pickup cue.
    WeaponPickup,
    /// Power-up pickup cue.
    PowerPickup,
    /// Teleporter activation.
    Teleport,
    /// Switch press or reset cue.
    Switch,
    /// Exit switch press cue.
    ExitSwitch,
    /// Door opening cue.
    DoorOpen,
    /// Door closing cue.
    DoorClose,
    /// Blazing door opening cue.
    BlazingDoorOpen,
    /// Blazing door closing cue.
    BlazingDoorClose,
    /// Stone floor or ceiling moving cue.
    StoneMove,
    /// Platform starting or reversing cue.
    PlatformStart,
    /// Floor, platform, or silent crusher reaching its destination.
    PlatformStop,
    /// Player pain cue.
    PlayerPain,
    /// Player death cue.
    PlayerDeath,
    /// Player death cue for a death below minus 50 health in a commercial
    /// game, which Doom and its sequels play as `DSPDIEHI`.
    PlayerDeathHigh,
    /// Barrel explosion and intermission tally completion cue.
    Explosion,
    /// Shotgun cock and intermission advance cue.
    ShotgunCock,
    /// Failed use against a solid wall.
    NoWay,
    /// Player grunt on locked use or a hard landing.
    Grunt,
}

impl SoundEffect {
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
