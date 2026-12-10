use crate::language::original_string;

/// Doom gameplay feedback shown to the player.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GameMessage {
    GreenArmor,
    BlueArmor,
    HealthBonus,
    ArmorBonus,
    Stimpack,
    Medikit,
    NeededMedikit,
    SoulSphere,
    BlueCard,
    YellowCard,
    RedCard,
    BlueSkull,
    YellowSkull,
    RedSkull,
    Invulnerability,
    Berserk,
    Invisibility,
    RadiationSuit,
    ComputerMap,
    LightAmplification,
    MegaSphere,
    Clip,
    BulletBox,
    Rocket,
    RocketBox,
    EnergyCell,
    EnergyCellPack,
    Shells,
    ShellBox,
    Backpack,
    Bfg9000,
    Chaingun,
    Chainsaw,
    RocketLauncher,
    PlasmaGun,
    Shotgun,
    SuperShotgun,
    NeedBlueKey,
    NeedRedKey,
    NeedYellowKey,
    NeedBlueCard,
    NeedRedCard,
    NeedYellowCard,
    NeedBlueSkull,
    NeedRedSkull,
    NeedYellowSkull,
    NeedAnyKey,
    NeedThreeKeys,
    NeedSixKeys,
    NeedBlueKeyForObject,
    NeedRedKeyForObject,
    NeedYellowKeyForObject,
    MusicChanged,
    MusicSelectionImpossible,
    DegreelessnessOn,
    DegreelessnessOff,
    AllWeaponsAndKeys,
    AllWeapons,
    NoClippingOn,
    NoClippingOff,
    BeholdPowers,
    PowerToggled,
    Choppers,
    ChangingLevel,
    /// The gamma correction level just chosen, 0 for off.
    Gamma(u8),
    FollowOn,
    FollowOff,
    GridOn,
    GridOff,
    /// The automap mark slot just placed.
    MarkedSpot(u8),
    MarksCleared,
    /// The player's angle and position, as the original's binary angle
    /// and fixed-point coordinates.
    Position {
        angle: u32,
        x: i32,
        y: i32,
    },
    MessagesOn,
    MessagesOff,
    DetailHigh,
    DetailLow,
}

impl GameMessage {
    pub const ALL: &[Self] = &[
        Self::GreenArmor,
        Self::BlueArmor,
        Self::HealthBonus,
        Self::ArmorBonus,
        Self::Stimpack,
        Self::Medikit,
        Self::NeededMedikit,
        Self::SoulSphere,
        Self::BlueCard,
        Self::YellowCard,
        Self::RedCard,
        Self::BlueSkull,
        Self::YellowSkull,
        Self::RedSkull,
        Self::Invulnerability,
        Self::Berserk,
        Self::Invisibility,
        Self::RadiationSuit,
        Self::ComputerMap,
        Self::LightAmplification,
        Self::MegaSphere,
        Self::Clip,
        Self::BulletBox,
        Self::Rocket,
        Self::RocketBox,
        Self::EnergyCell,
        Self::EnergyCellPack,
        Self::Shells,
        Self::ShellBox,
        Self::Backpack,
        Self::Bfg9000,
        Self::Chaingun,
        Self::Chainsaw,
        Self::RocketLauncher,
        Self::PlasmaGun,
        Self::Shotgun,
        Self::SuperShotgun,
        Self::NeedBlueKey,
        Self::NeedRedKey,
        Self::NeedYellowKey,
        Self::NeedBlueCard,
        Self::NeedRedCard,
        Self::NeedYellowCard,
        Self::NeedBlueSkull,
        Self::NeedRedSkull,
        Self::NeedYellowSkull,
        Self::NeedAnyKey,
        Self::NeedThreeKeys,
        Self::NeedSixKeys,
        Self::NeedBlueKeyForObject,
        Self::NeedRedKeyForObject,
        Self::NeedYellowKeyForObject,
        Self::MusicChanged,
        Self::MusicSelectionImpossible,
        Self::DegreelessnessOn,
        Self::DegreelessnessOff,
        Self::AllWeaponsAndKeys,
        Self::AllWeapons,
        Self::NoClippingOn,
        Self::NoClippingOff,
        Self::BeholdPowers,
        Self::PowerToggled,
        Self::Choppers,
        Self::ChangingLevel,
        Self::Gamma(0),
        Self::Gamma(1),
        Self::Gamma(2),
        Self::Gamma(3),
        Self::Gamma(4),
        Self::FollowOn,
        Self::FollowOff,
        Self::GridOn,
        Self::GridOff,
        Self::MarkedSpot(0),
        Self::MarksCleared,
        Self::Position { angle: 0, x: 0, y: 0 },
        Self::MessagesOn,
        Self::MessagesOff,
        Self::DetailHigh,
        Self::DetailLow,
    ];

    /// The message as shown; a marked spot adds its slot number. Source:
    /// `AM_Responder`.
    #[must_use]
    pub fn text(self) -> std::borrow::Cow<'static, str> {
        match self {
            Self::MarkedSpot(slot) => {
                format!("{} {slot}", self.fixed_text()).into()
            }
            Self::Position { angle, x, y } => {
                format!("ang=0x{angle:x};x,y=(0x{x:x},0x{y:x})").into()
            }
            other => other.fixed_text().into(),
        }
    }

    fn fixed_text(self) -> &'static str {
        let name = match self.redlink_text() {
            Ok(text) => return text,
            Err(name) => name,
        };
        original_string(name).unwrap_or(name)
    }

    /// The Boom key-lock text, from room4doom (see
    /// `docs/third-party-notices.md`), or else the original's source name.
    const fn redlink_text(self) -> Result<&'static str, &'static str> {
        Ok(match self {
            Self::NeedBlueCard => "You need a blue card to open this door",
            Self::NeedRedCard => "You need a red card to open this door",
            Self::NeedYellowCard => "You need a yellow card to open this door",
            Self::NeedBlueSkull => "You need a blue skull to open this door",
            Self::NeedRedSkull => "You need a red skull to open this door",
            Self::NeedYellowSkull => {
                "You need a yellow skull to open this door"
            }
            Self::NeedAnyKey => "You need a key to open this door",
            Self::NeedThreeKeys => "You need all three keys to open this door",
            Self::NeedSixKeys => "You need all six keys to open this door",
            Self::Position { .. } => "",
            other => return Err(other.source_name()),
        })
    }

    const fn source_name(self) -> &'static str {
        match self {
            Self::GreenArmor => "GOTARMOR",
            Self::BlueArmor => "GOTMEGA",
            Self::HealthBonus => "GOTHTHBONUS",
            Self::ArmorBonus => "GOTARMBONUS",
            Self::Stimpack => "GOTSTIM",
            Self::Medikit => "GOTMEDIKIT",
            Self::NeededMedikit => "GOTMEDINEED",
            Self::SoulSphere => "GOTSUPER",
            Self::BlueCard => "GOTBLUECARD",
            Self::YellowCard => "GOTYELWCARD",
            Self::RedCard => "GOTREDCARD",
            Self::BlueSkull => "GOTBLUESKUL",
            Self::YellowSkull => "GOTYELWSKUL",
            Self::RedSkull => "GOTREDSKULL",
            Self::Invulnerability => "GOTINVUL",
            Self::Berserk => "GOTBERSERK",
            Self::Invisibility => "GOTINVIS",
            Self::RadiationSuit => "GOTSUIT",
            Self::ComputerMap => "GOTMAP",
            Self::LightAmplification => "GOTVISOR",
            Self::MegaSphere => "GOTMSPHERE",
            Self::Clip => "GOTCLIP",
            Self::BulletBox => "GOTCLIPBOX",
            Self::Rocket => "GOTROCKET",
            Self::RocketBox => "GOTROCKBOX",
            Self::EnergyCell => "GOTCELL",
            Self::EnergyCellPack => "GOTCELLBOX",
            Self::Shells => "GOTSHELLS",
            Self::ShellBox => "GOTSHELLBOX",
            Self::Backpack => "GOTBACKPACK",
            Self::Bfg9000 => "GOTBFG9000",
            Self::Chaingun => "GOTCHAINGUN",
            Self::Chainsaw => "GOTCHAINSAW",
            Self::RocketLauncher => "GOTLAUNCHER",
            Self::PlasmaGun => "GOTPLASMA",
            Self::Shotgun => "GOTSHOTGUN",
            Self::SuperShotgun => "GOTSHOTGUN2",
            Self::NeedBlueKey => "PD_BLUEK",
            Self::NeedRedKey => "PD_REDK",
            Self::NeedYellowKey => "PD_YELLOWK",
            Self::NeedBlueKeyForObject => "PD_BLUEO",
            Self::NeedRedKeyForObject => "PD_REDO",
            Self::NeedYellowKeyForObject => "PD_YELLOWO",
            Self::MusicChanged => "STSTR_MUS",
            Self::MusicSelectionImpossible => "STSTR_NOMUS",
            Self::DegreelessnessOn => "STSTR_DQDON",
            Self::DegreelessnessOff => "STSTR_DQDOFF",
            Self::AllWeaponsAndKeys => "STSTR_KFAADDED",
            Self::AllWeapons => "STSTR_FAADDED",
            Self::NoClippingOn => "STSTR_NCON",
            Self::NoClippingOff => "STSTR_NCOFF",
            Self::BeholdPowers => "STSTR_BEHOLD",
            Self::PowerToggled => "STSTR_BEHOLDX",
            Self::Choppers => "STSTR_CHOPPERS",
            Self::ChangingLevel => "STSTR_CLEV",
            Self::FollowOn => "AMSTR_FOLLOWON",
            Self::FollowOff => "AMSTR_FOLLOWOFF",
            Self::GridOn => "AMSTR_GRIDON",
            Self::GridOff => "AMSTR_GRIDOFF",
            Self::MarksCleared => "AMSTR_MARKSCLEARED",
            Self::MessagesOn => "MSGON",
            Self::MessagesOff => "MSGOFF",
            Self::DetailHigh => "DETAILHI",
            Self::DetailLow => "DETAILLO",
            Self::Gamma(0) => "GAMMALVL0",
            Self::Gamma(1) => "GAMMALVL1",
            Self::Gamma(2) => "GAMMALVL2",
            Self::Gamma(3) => "GAMMALVL3",
            Self::Gamma(_) => "GAMMALVL4",
            Self::MarkedSpot(_) => "AMSTR_MARKEDSPOT",
            _ => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::GameMessage;

    #[test]
    fn a_marked_spot_names_its_slot() {
        assert_eq!(GameMessage::MarkedSpot(3).text(), "Marked Spot 3");
        assert_eq!(GameMessage::GridOn.text(), "Grid ON");
        let position = GameMessage::Position {
            angle: 0x4000_0000,
            x: -0x10000,
            y: 0x20_0000,
        };
        assert_eq!(position.text(), "ang=0x40000000;x,y=(0xffff0000,0x200000)");
    }

    #[test]
    fn every_original_message_has_its_string() {
        for message in GameMessage::ALL {
            if let Err(name) = message.redlink_text() {
                assert!(
                    super::original_string(name).is_some(),
                    "{message:?} names {name:?}"
                );
            }
        }
    }
}
