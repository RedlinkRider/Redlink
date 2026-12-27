//! The original's messages for pickups, locked doors, cheats and settings.

use crate::GameDefinitions;

/// Doom gameplay feedback shown to the player.
///
/// ```
/// use redlink_definitions::{
///     GameDefinitions, GameMessage, GameMission, classic_map_title, common_string,
/// };
///
/// let game = GameDefinitions::builtin();
/// assert_eq!(GameMessage::GreenArmor.text(game), common_string("GOTARMOR").ok_or("missing text")?);
/// let mission = GameMission::Tnt;
/// let title = classic_map_title(game, mission, "thustr_1");
/// assert_eq!(title, mission.string("THUSTR_1"));
/// # Ok::<(), &'static str>(())
/// ```
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GameMessage {
    /// Message for picking up green armor.
    GreenArmor,
    /// Message for picking up blue armor.
    BlueArmor,
    /// Message for picking up a health bonus.
    HealthBonus,
    /// Message for picking up an armor bonus.
    ArmorBonus,
    /// Message for picking up a stimpack.
    Stimpack,
    /// Message for picking up a medikit.
    Medikit,
    /// Medikit pickup when the player was badly hurt.
    NeededMedikit,
    /// Message for picking up a soul sphere.
    SoulSphere,
    /// Message for picking up a blue keycard.
    BlueCard,
    /// Message for picking up a yellow keycard.
    YellowCard,
    /// Message for picking up a red keycard.
    RedCard,
    /// Message for picking up a blue skull key.
    BlueSkull,
    /// Message for picking up a yellow skull key.
    YellowSkull,
    /// Message for picking up a red skull key.
    RedSkull,
    /// Message for picking up an invulnerability sphere.
    Invulnerability,
    /// Message for picking up a berserk pack.
    Berserk,
    /// Message for picking up an invisibility sphere.
    Invisibility,
    /// Message for picking up a radiation suit.
    RadiationSuit,
    /// Message for picking up a computer map.
    ComputerMap,
    /// Message for picking up light amplification goggles.
    LightAmplification,
    /// Message for picking up a megasphere.
    MegaSphere,
    /// Message for picking up a clip.
    Clip,
    /// Message for picking up a box of bullets.
    BulletBox,
    /// Message for picking up a rocket.
    Rocket,
    /// Message for picking up a box of rockets.
    RocketBox,
    /// Message for picking up an energy cell.
    EnergyCell,
    /// Message for picking up an energy cell pack.
    EnergyCellPack,
    /// Message for picking up shells.
    Shells,
    /// Message for picking up a box of shells.
    ShellBox,
    /// Message for picking up a backpack.
    Backpack,
    /// Message for picking up the BFG 9000.
    Bfg9000,
    /// Message for picking up a chaingun.
    Chaingun,
    /// Message for picking up a chainsaw.
    Chainsaw,
    /// Message for picking up a rocket launcher.
    RocketLauncher,
    /// Message for picking up a plasma gun.
    PlasmaGun,
    /// Message for picking up a shotgun.
    Shotgun,
    /// Message for picking up a super shotgun.
    SuperShotgun,
    /// Message that a blue key is required.
    NeedBlueKey,
    /// Message that a red key is required.
    NeedRedKey,
    /// Message that a yellow key is required.
    NeedYellowKey,
    /// Message that a blue keycard is required.
    NeedBlueCard,
    /// Message that a red keycard is required.
    NeedRedCard,
    /// Message that a yellow keycard is required.
    NeedYellowCard,
    /// Message that a blue skull key is required.
    NeedBlueSkull,
    /// Message that a red skull key is required.
    NeedRedSkull,
    /// Message that a yellow skull key is required.
    NeedYellowSkull,
    /// Message that a key is required.
    NeedAnyKey,
    /// Message that all three keys are required.
    NeedThreeKeys,
    /// Message that all six keys are required.
    NeedSixKeys,
    /// Message that a blue key is required for an object.
    NeedBlueKeyForObject,
    /// Message that a red key is required for an object.
    NeedRedKeyForObject,
    /// Message that a yellow key is required for an object.
    NeedYellowKeyForObject,
    /// Message shown when the music changes.
    MusicChanged,
    /// Message shown when the requested music cannot be selected.
    MusicSelectionImpossible,
    /// Message shown when degreelessness mode is enabled.
    DegreelessnessOn,
    /// Message shown when degreelessness mode is disabled.
    DegreelessnessOff,
    /// Message shown when all weapons and keys are granted.
    AllWeaponsAndKeys,
    /// Message shown when all weapons are granted.
    AllWeapons,
    /// Message shown when no-clipping is enabled.
    NoClippingOn,
    /// Message shown when no-clipping is disabled.
    NoClippingOff,
    /// Prompt to choose a power to toggle.
    BeholdPowers,
    /// Message shown when a power is toggled.
    PowerToggled,
    /// Message shown when the choppers cheat is activated.
    Choppers,
    /// Message shown when changing level.
    ChangingLevel,
    /// The gamma correction level just chosen, 0 for off.
    Gamma(u8),
    /// Message shown when automap follow mode is enabled.
    FollowOn,
    /// Message shown when automap follow mode is disabled.
    FollowOff,
    /// Message shown when the automap grid is enabled.
    GridOn,
    /// Message shown when the automap grid is disabled.
    GridOff,
    /// The automap mark slot just placed.
    MarkedSpot(u8),
    /// Message shown when automap marks are cleared.
    MarksCleared,
    /// The player's angle and position, as the original's binary angle
    /// and fixed-point coordinates.
    Position {
        /// Binary angle reported by the position message.
        angle: u32,
        /// Fixed-point east/west coordinate reported by the position message.
        x: i32,
        /// Fixed-point north/south coordinate reported by the position message.
        y: i32,
    },
    /// Message shown when player messages are enabled.
    MessagesOn,
    /// Message shown when player messages are disabled.
    MessagesOff,
    /// Message shown when high detail is enabled.
    DetailHigh,
    /// Message shown when low detail is enabled.
    DetailLow,
    /// Message shown when the game is saved.
    GameSaved,
    /// Message that a loaded game was saved with other WADs mounted.
    SavedWithOtherWads,
}

impl GameMessage {
    /// Built-in messages with sample values for parameterized variants.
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
        Self::GameSaved,
        Self::SavedWithOtherWads,
    ];

    /// The message as shown; a marked spot adds its slot number. Source:
    /// `AM_Responder`. See the [example](Self).
    #[must_use]
    pub fn text(self, game: &GameDefinitions) -> std::borrow::Cow<'_, str> {
        match self {
            Self::MarkedSpot(slot) => {
                format!("{} {slot}", self.fixed_text(game)).into()
            }
            Self::Position { angle, x, y } => {
                format!("ang=0x{angle:x};x,y=(0x{x:x},0x{y:x})").into()
            }
            other => other.fixed_text(game).into(),
        }
    }

    fn fixed_text(self, game: &GameDefinitions) -> &str {
        let name = match self.redlink_text() {
            Ok(text) => return text,
            Err(name) => name,
        };
        game.common_string(name).unwrap_or(name)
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
            Self::SavedWithOtherWads => "This game was saved with other WADs",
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
            Self::GameSaved => "GGSAVED",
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
    use crate::GameDefinitions;

    #[test]
    fn a_marked_spot_names_its_slot() {
        assert_eq!(
            GameMessage::MarkedSpot(3).text(GameDefinitions::builtin()),
            "Marked Spot 3"
        );
        assert_eq!(
            GameMessage::GridOn.text(GameDefinitions::builtin()),
            "Grid ON"
        );
        let position = GameMessage::Position {
            angle: 0x4000_0000,
            x: -0x10000,
            y: 0x20_0000,
        };
        assert_eq!(
            position.text(GameDefinitions::builtin()),
            "ang=0x40000000;x,y=(0xffff0000,0x200000)"
        );
    }

    #[test]
    fn every_original_message_has_its_string() {
        for message in GameMessage::ALL {
            if let Err(name) = message.redlink_text() {
                assert!(
                    crate::common_string(name).is_some(),
                    "{message:?} names {name:?}"
                );
            }
        }
    }
}
