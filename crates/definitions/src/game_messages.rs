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

    const fn fixed_text(self) -> &'static str {
        match self {
            Self::GreenArmor => "Picked up the armor.",
            Self::BlueArmor => "Picked up the MegaArmor!",
            Self::HealthBonus => "Picked up a health bonus.",
            Self::ArmorBonus => "Picked up an armor bonus.",
            Self::Stimpack => "Picked up a stimpack.",
            Self::Medikit => "Picked up a medikit.",
            Self::NeededMedikit => "Picked up a medikit that you REALLY need!",
            Self::SoulSphere => "Supercharge!",
            Self::BlueCard => "Picked up a blue keycard.",
            Self::YellowCard => "Picked up a yellow keycard.",
            Self::RedCard => "Picked up a red keycard.",
            Self::BlueSkull => "Picked up a blue skull key.",
            Self::YellowSkull => "Picked up a yellow skull key.",
            Self::RedSkull => "Picked up a red skull key.",
            Self::Invulnerability => "Invulnerability!",
            Self::Berserk => "Berserk!",
            Self::Invisibility => "Partial Invisibility",
            Self::RadiationSuit => "Radiation Shielding Suit",
            Self::ComputerMap => "Computer Area Map",
            Self::LightAmplification => "Light Amplification Visor",
            Self::MegaSphere => "MegaSphere!",
            Self::Clip => "Picked up a clip.",
            Self::BulletBox => "Picked up a box of bullets.",
            Self::Rocket => "Picked up a rocket.",
            Self::RocketBox => "Picked up a box of rockets.",
            Self::EnergyCell => "Picked up an energy cell.",
            Self::EnergyCellPack => "Picked up an energy cell pack.",
            Self::Shells => "Picked up 4 shotgun shells.",
            Self::ShellBox => "Picked up a box of shotgun shells.",
            Self::Backpack => "Picked up a backpack full of ammo!",
            Self::Bfg9000 => "You got the BFG9000!  Oh, yes.",
            Self::Chaingun => "You got the chaingun!",
            Self::Chainsaw => "A chainsaw!  Find some meat!",
            Self::RocketLauncher => "You got the rocket launcher!",
            Self::PlasmaGun => "You got the plasma gun!",
            Self::Shotgun => "You got the shotgun!",
            Self::SuperShotgun => "You got the super shotgun!",
            Self::NeedBlueKey => "You need a blue key to open this door",
            Self::NeedRedKey => "You need a red key to open this door",
            Self::NeedYellowKey => "You need a yellow key to open this door",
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
            Self::NeedBlueKeyForObject => {
                "You need a blue key to activate this object"
            }
            Self::NeedRedKeyForObject => {
                "You need a red key to activate this object"
            }
            Self::NeedYellowKeyForObject => {
                "You need a yellow key to activate this object"
            }
            Self::MusicChanged => "Music Change",
            Self::MusicSelectionImpossible => "IMPOSSIBLE SELECTION",
            Self::DegreelessnessOn => "Degreelessness Mode On",
            Self::DegreelessnessOff => "Degreelessness Mode Off",
            Self::AllWeaponsAndKeys => "Very Happy Ammo Added",
            Self::AllWeapons => "Ammo (no keys) Added",
            Self::NoClippingOn => "No Clipping Mode ON",
            Self::NoClippingOff => "No Clipping Mode OFF",
            Self::BeholdPowers => {
                "inVuln, Str, Inviso, Rad, Allmap, or Lite-amp"
            }
            Self::PowerToggled => "Power-up Toggled",
            Self::Choppers => "... doesn't suck - GM",
            Self::ChangingLevel => "Changing Level...",
            Self::Gamma(0) => "Gamma correction OFF",
            Self::Gamma(1) => "Gamma correction level 1",
            Self::Gamma(2) => "Gamma correction level 2",
            Self::Gamma(3) => "Gamma correction level 3",
            Self::Gamma(_) => "Gamma correction level 4",
            Self::FollowOn => "Follow Mode ON",
            Self::FollowOff => "Follow Mode OFF",
            Self::GridOn => "Grid ON",
            Self::GridOff => "Grid OFF",
            Self::MarkedSpot(_) => "Marked Spot",
            Self::MarksCleared => "All Marks Cleared",
            Self::Position { .. } => "",
            Self::MessagesOn => "Messages ON",
            Self::MessagesOff => "Messages OFF",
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
}
