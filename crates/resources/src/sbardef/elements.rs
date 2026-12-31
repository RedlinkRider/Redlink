//! What a status bar is made of.

use redlink_definitions::LumpName;
use serde_json::Value;

use super::{
    Fonts, MinimapBackground, StatusBarCondition, StatusBarFont, StatusBarText,
    StatusBarWidget, widgets,
};
use crate::json_lump::{
    Object, Reader, Step, flag, integer, name, number, optional_name, tics,
};

/// Something that a status bar shows, or a group of such things.
#[derive(Clone, Debug, PartialEq)]
pub struct StatusBarElement {
    /// Where it is, counted from the place of the element around it.
    pub position: [i32; 2],
    /// Which part of it lies there.
    pub alignment: StatusBarAlignment,
    /// The lump of a table that mixes it with what lies behind.
    pub transparency: Option<LumpName>,
    /// Whether it is mixed by the table of the game.
    pub translucent: bool,
    /// The table that gives it other colors.
    pub translation: Option<LumpName>,
    /// What has to be so for it to show, together with its children.
    pub conditions: Vec<StatusBarCondition>,
    /// What it is.
    pub kind: StatusBarElementKind,
    /// The elements that move and vanish with it. They lie over it.
    pub children: Vec<Self>,
}

/// Which part of an element lies at its place, and what else moves it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct StatusBarAlignment {
    /// Which column.
    pub across: StatusBarAlign,
    /// Which row.
    pub down: StatusBarAlign,
    /// Whether the offsets of a picture, to the left and to the top, do not
    /// count.
    pub ignores_offsets: [bool; 2],
    /// To which edge of a screen wider than 4:3 it moves, if to any.
    pub side: Option<WideSide>,
}

/// An edge of a wide screen.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WideSide {
    /// The left one.
    Left,
    /// The right one.
    Right,
}

/// The part of a picture that shows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StatusBarCrop {
    /// Its width, or else up to the right edge of the picture.
    pub width: Option<u16>,
    /// Its height, or else up to the bottom of the picture.
    pub height: Option<u16>,
    /// Where it starts: how far from the left and from the top.
    pub from: [i32; 2],
    /// Whether that is counted from the middle of the picture instead.
    pub centered: bool,
}

/// Which part of something lies at a place.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum StatusBarAlign {
    /// The left or the top.
    #[default]
    Start,
    /// The middle.
    Middle,
    /// The right or the bottom.
    End,
}

/// What an element is.
#[derive(Clone, Debug, PartialEq)]
pub enum StatusBarElementKind {
    /// Nothing itself, only a place for others.
    Canvas,
    /// A picture.
    Graphic {
        /// The picture.
        patch: LumpName,
        /// The part of it that shows, if not all.
        crop: Option<StatusBarCrop>,
    },
    /// Pictures that take turns; at least one.
    Animation {
        /// The pictures.
        frames: Vec<StatusBarFrame>,
    },
    /// The player's face.
    Face {
        /// The part of it that shows, if not all.
        crop: Option<StatusBarCrop>,
    },
    /// What lies behind the face: a picture in the color of the player.
    FaceBackground {
        /// The part of it that shows, if not all.
        crop: Option<StatusBarCrop>,
    },
    /// A number.
    Number {
        /// Which one.
        number: StatusBarNumber,
        /// Its font, counted in [`StatusBars::number_fonts`].
        ///
        /// [`StatusBars::number_fonts`]: super::StatusBars::number_fonts
        font: usize,
        /// How many digits it has at most, with the minus.
        max_length: u8,
        /// Whether a percent sign follows.
        percent: bool,
    },
    /// Its children one after the other, without gaps for those that do not
    /// show. Its alignment counts for all of them together.
    List {
        /// Whether they stand side by side instead of one below the other.
        horizontal: bool,
        /// The room between two of them.
        spacing: i32,
    },
    /// A text.
    Text {
        /// Which one.
        text: StatusBarText,
        /// Its font, counted in [`StatusBars::hud_fonts`].
        ///
        /// [`StatusBars::hud_fonts`]: super::StatusBars::hud_fonts
        font: usize,
    },
    /// A text that the game puts together. The specification calls it a
    /// component.
    Widget {
        /// Which one.
        widget: StatusBarWidget,
        /// Its font, counted in [`StatusBars::hud_fonts`].
        ///
        /// [`StatusBars::hud_fonts`]: super::StatusBars::hud_fonts
        font: usize,
        /// Whether its parts stand one below the other.
        vertical: bool,
        /// How long it shows, if it does not stay.
        tics: Option<u32>,
    },
    /// The player's weapons, while they change.
    Carousel,
    /// A small map around the player.
    Minimap {
        /// Its width and height.
        size: [u16; 2],
        /// What lies behind it.
        background: MinimapBackground,
        /// How many times 1024 map units it shows from side to side.
        scale: f32,
    },
}

/// One picture of an animation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StatusBarFrame {
    /// The picture.
    pub patch: LumpName,
    /// How long it shows, at least 1.
    pub tics: u32,
}

/// A number that a status bar can show. Weapons and ammunition are numbered as
/// in DeHackEd; numbers that no weapon or ammunition has are kept.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StatusBarNumber {
    /// Health.
    Health,
    /// Armor.
    Armor,
    /// Other players shot.
    Frags,
    /// The ammunition held of a kind.
    Ammo(i32),
    /// The ammunition for the ready weapon.
    ReadyAmmo,
    /// The most that can be held of a kind of ammunition.
    MaxAmmo(i32),
    /// The ammunition for a weapon.
    WeaponAmmo(i32),
    /// The most that can be held of the ammunition for a weapon.
    WeaponMaxAmmo(i32),
    /// Monsters killed on the map.
    Kills,
    /// Items found on the map.
    Items,
    /// Secrets found on the map.
    Secrets,
    /// The share of the monsters killed.
    KillsPercent,
    /// The share of the items found.
    ItemsPercent,
    /// The share of the secrets found.
    SecretsPercent,
    /// All monsters of the map.
    MaxKills,
    /// All items of the map.
    MaxItems,
    /// All secrets of the map.
    MaxSecrets,
    /// The seconds that a power lasts. In this order, counted from 0:
    /// invulnerability, berserk, partial invisibility, radiation suit,
    /// computer map, light amplification.
    PowerSeconds(i32),
    /// Health as a share of 100. Only conditions ask for this and what
    /// follows.
    HealthPercent,
    /// Armor as a share of what the worn one gives.
    ArmorPercent,
    /// The ammunition for the ready weapon, as a share of the most.
    ReadyAmmoPercent,
    /// The ammunition of a kind, as a share of the most.
    AmmoPercent(i32),
    /// What is left of a power, as a share of its whole time.
    PowerPercent(i32),
    /// The number of the map.
    Level,
}

impl StatusBarNumber {
    fn read(element: &Object) -> Result<Self, String> {
        let param = integer(element, "param")?;
        Ok(match element.get("type").and_then(Value::as_u64) {
            Some(0) => Self::Health,
            Some(1) => Self::Armor,
            Some(2) => Self::Frags,
            Some(3) => Self::Ammo(param),
            Some(4) => Self::ReadyAmmo,
            Some(5) => Self::MaxAmmo(param),
            Some(6) => Self::WeaponAmmo(param),
            Some(7) => Self::WeaponMaxAmmo(param),
            Some(8) => Self::Kills,
            Some(9) => Self::Items,
            Some(10) => Self::Secrets,
            Some(11) => Self::KillsPercent,
            Some(12) => Self::ItemsPercent,
            Some(13) => Self::SecretsPercent,
            Some(14) => Self::MaxKills,
            Some(15) => Self::MaxItems,
            Some(16) => Self::MaxSecrets,
            Some(17) => Self::PowerSeconds(param),
            _ => return Err("`type` needs to be from 0 to 17".to_owned()),
        })
    }
}

/// The fields that every kind of element can have.
const COMMON_FIELDS: [&str; 10] = [
    "name",
    "x",
    "y",
    "alignment",
    "tranmap",
    "translation",
    "translucency",
    "conditions",
    "children",
    "comment",
];

/// The kinds of elements, with the fields that only they have.
const KINDS: [(&str, &[&str]); 12] = [
    ("canvas", &[]),
    ("graphic", &["patch", "crop"]),
    ("animation", &["frames"]),
    ("face", &["crop"]),
    ("facebackground", &["crop"]),
    ("number", &["font", "type", "param", "maxlength"]),
    ("percent", &["font", "type", "param", "maxlength"]),
    ("list", &["horizontal", "spacing"]),
    ("string", &["type", "data", "font"]),
    ("component", &["type", "font", "vertical", "duration"]),
    ("carousel", &[]),
    ("minimap", &["width", "height", "background", "scale"]),
];

impl<'a> Reader<'a, Fonts> {
    /// The elements within a status bar or another element.
    pub(super) fn elements(
        &mut self,
        parent: &'a Object,
    ) -> Vec<StatusBarElement> {
        self.list(parent, "children", "an element", Self::element)
    }

    fn element(
        &mut self,
        element: &'a Object,
    ) -> Result<StatusBarElement, String> {
        let known = KINDS.iter().find_map(|(kind, own_fields)| {
            let fields = element.get(*kind)?.as_object()?;
            Some((*kind, *own_fields, fields))
        });
        let Some((kind, own_fields, fields)) = known else {
            let kinds: Vec<_> = element.keys().map(String::as_str).collect();
            return Err(format!("no known kind in `{}`", kinds.join("`, `")));
        };
        self.place.push(Step::Key(kind));
        self.check_fields(kind, fields, &[&COMMON_FIELDS, own_fields].concat());
        let element = self.element_of(kind, fields);
        self.place.pop();
        element
    }

    /// What has to be so for an element to show. A condition that cannot be
    /// read costs the element, as it would show at the wrong time.
    fn conditions(
        &mut self,
        element: &'a Object,
    ) -> Result<Vec<StatusBarCondition>, String> {
        let list = element.get("conditions").and_then(Value::as_array);
        let conditions = self.list(
            element,
            "conditions",
            "a condition",
            StatusBarCondition::read,
        );
        if conditions.len() < list.map_or(0, Vec::len) {
            return Err("it needs all its conditions".to_owned());
        }
        Ok(conditions)
    }

    fn element_of(
        &mut self,
        kind: &str,
        fields: &'a Object,
    ) -> Result<StatusBarElement, String> {
        Ok(StatusBarElement {
            position: [integer(fields, "x")?, integer(fields, "y")?],
            alignment: alignment(integer(fields, "alignment")?),
            transparency: optional_name(fields, "tranmap")?,
            translucent: flag(fields, "translucency")?,
            translation: optional_name(fields, "translation")?,
            conditions: self.conditions(fields)?,
            kind: match kind {
                "graphic" => StatusBarElementKind::Graphic {
                    patch: name(fields, "patch")?,
                    crop: crop(fields)?,
                },
                "animation" => {
                    StatusBarElementKind::Animation { frames: frames(fields)? }
                }
                "face" => StatusBarElementKind::Face { crop: crop(fields)? },
                "facebackground" => {
                    StatusBarElementKind::FaceBackground { crop: crop(fields)? }
                }
                "number" | "percent" => StatusBarElementKind::Number {
                    number: StatusBarNumber::read(fields)?,
                    font: font(&self.shared.numbers, fields)?,
                    max_length: u8::try_from(integer(fields, "maxlength")?)
                        .map_err(|_| "`maxlength` needs a small number")?,
                    percent: kind == "percent",
                },
                _ => widgets::kind(kind, fields, self)?,
            },
            children: self.elements(fields),
        })
    }
}

fn frames(animation: &Object) -> Result<Vec<StatusBarFrame>, String> {
    let list = animation.get("frames").and_then(Value::as_array);
    let list = list.filter(|it| !it.is_empty());
    let frames = list.ok_or("`frames` needs a list")?.iter();
    frames
        .map(|frame| {
            let frame = frame.as_object().ok_or("a frame needs fields")?;
            Ok(StatusBarFrame {
                patch: name(frame, "lump")?,
                tics: tics(number(frame, "duration")?),
            })
        })
        .collect()
}

/// The part of a picture that the field `crop` asks for.
fn crop(element: &Object) -> Result<Option<StatusBarCrop>, String> {
    let fields = match element.get("crop") {
        None | Some(Value::Null) => return Ok(None),
        Some(fields) => fields.as_object().ok_or("`crop` needs fields")?,
    };
    let length = |key| match integer(fields, key)? {
        // As without the field.
        0 => Ok(None),
        length => u16::try_from(length)
            .map(Some)
            .map_err(|_| format!("`{key}` needs a number above 0")),
    };
    Ok(Some(StatusBarCrop {
        width: length("width")?,
        height: length("height")?,
        from: [integer(fields, "left")?, integer(fields, "top")?],
        centered: flag(fields, "center")?,
    }))
}

/// Which of `fonts` the element names.
pub(super) fn font(
    fonts: &[StatusBarFont],
    element: &Object,
) -> Result<usize, String> {
    let font = element.get("font").and_then(Value::as_str);
    let font = font.ok_or("`font` needs the name of a font")?;
    fonts
        .iter()
        .position(|it| it.name.eq_ignore_ascii_case(font))
        .ok_or_else(|| format!("there is no font `{font}`"))
}

/// The meaning of the bits in the field `alignment`.
const fn alignment(bits: i32) -> StatusBarAlignment {
    const fn align(bits: i32) -> StatusBarAlign {
        if bits & 1 != 0 {
            StatusBarAlign::Middle
        } else if bits & 2 != 0 {
            StatusBarAlign::End
        } else {
            StatusBarAlign::Start
        }
    }
    StatusBarAlignment {
        across: align(bits),
        down: align(bits >> 2),
        ignores_offsets: [bits & 0x10 != 0, bits & 0x20 != 0],
        side: if bits & 0x40 != 0 {
            Some(WideSide::Left)
        } else if bits & 0x80 != 0 {
            Some(WideSide::Right)
        } else {
            None
        },
    }
}
