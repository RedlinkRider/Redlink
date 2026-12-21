//! Doom's status-bar patch layout, adapted from the mounted IWAD.

use redlink_engine::{
    AmmoType, KeyColor, KeyItem, KeyLock, PlayerBody, PlayerInventory,
    WeaponType,
};
use redlink_render::ScreenSprite;
use redlink_resources::{LumpName, Namespace, ResourceStore};

use crate::screen::{ScreenFont, ScreenPicture, ScreenPictures};

pub(crate) mod face;

use face::{DEAD_PICTURE, Face, GOD_PICTURE, expression_picture_names};

pub(crate) const STATUS_BAR_TOP: f32 = 168.0;
const STATUS_BAR_WIDTH: f32 = 320.0;
pub(crate) const SCREEN_HEIGHT: f32 = 200.0;
/// Every HUD number is right-aligned in this many digits.
const NUMBER_PLACES: u8 = 3;
/// Gap between the fullscreen HUD and the bottom edge; twice this to the left.
const FULLSCREEN_HUD_MARGIN: f32 = 4.0;
/// Size of the red health and armor digits beside the fullscreen HUD's icons.
const FULLSCREEN_RED_DIGIT_SIZE: f32 = 0.65;
const MARK_TO_NUMBER_GAP: f32 = 5.0;
const READOUT_GAP: f32 = 12.0;
const ARMOR_TO_KEYS_GAP: f32 = 14.0;
const KEY_GAP: f32 = 6.0;
const ROW_GAP: f32 = 8.0;
/// The weapons the arms panel's numbers 2 to 7 light up for. Classic Doom
/// lights 3 for the shotgun only, not the super shotgun.
const ARMS: [WeaponType; 6] = [
    WeaponType::Pistol,
    WeaponType::Shotgun,
    WeaponType::Chaingun,
    WeaponType::RocketLauncher,
    WeaponType::PlasmaRifle,
    WeaponType::Bfg9000,
];

/// Available patches required to compose the normal single-player HUD.
pub(crate) fn picture_names(resources: &ResourceStore) -> Vec<LumpName> {
    let patches = ["STBAR", "STARMS", "STTPRCNT", "STTMINUS"]
        .into_iter()
        .chain([GOD_PICTURE, DEAD_PICTURE])
        .map(str::to_owned)
        .chain((0..face::pain_level_count()).flat_map(expression_picture_names))
        .chain((0..10).flat_map(|digit| {
            [
                format!("STTNUM{digit}"),
                format!("STYSNUM{digit}"),
                format!("STGNUM{digit}"),
            ]
        }))
        .chain((0..6).map(|index| format!("STKEYS{index}")));
    let patches = patches
        .filter_map(|name| LumpName::parse(&name).ok())
        .filter(|&name| resources.find(Namespace::Global, name).is_some())
        .collect::<Vec<_>>();
    let pickups = ["STIMA0", "ARM1A0", "CLIPA0", "SHELA0", "CELLA0", "ROCKA0"]
        .into_iter()
        .filter_map(|name| LumpName::parse(name).ok())
        .filter(|&name| resources.find(Namespace::Sprites, name).is_some());
    patches.into_iter().chain(pickups).collect()
}

/// The ammo types in both HUDs' order.
const AMMO: [AmmoType; 4] =
    [AmmoType::Bullets, AmmoType::Shells, AmmoType::Cells, AmmoType::Rockets];
/// Stand-ins for missing ammo icons, in [`AMMO`] order.
const AMMO_LABELS: [&str; 4] = ["B", "S", "C", "R"];

/// The key colours of the status bar, top to bottom.
const STATUS_BAR_KEY_COLORS: [KeyColor; 3] =
    [KeyColor::Red, KeyColor::Blue, KeyColor::Yellow];
/// The key colours of the fullscreen HUD, left to right.
const FULLSCREEN_KEY_COLORS: [KeyColor; 3] =
    [KeyColor::Blue, KeyColor::Yellow, KeyColor::Red];

/// What the fullscreen HUD shows: the numbers and the key held of each colour.
pub(crate) struct FullscreenHudValues {
    health: u16,
    armor: u16,
    /// Bullets, shells, cells and rockets.
    ammo: [u16; 4],
    keys: [Option<KeyItem>; 3],
}

impl FullscreenHudValues {
    pub(crate) fn new(inventory: PlayerInventory, player: &PlayerBody) -> Self {
        Self {
            health: inventory.health(),
            armor: inventory.armor(),
            ammo: AMMO.map(|kind| inventory.ammo(kind)),
            keys: FULLSCREEN_KEY_COLORS.map(|color| held_key(player, color)),
        }
    }
}

/// IWAD artwork used by both HUDs.
#[derive(Clone, Debug)]
pub(crate) struct HudArt {
    status_bar: Option<ScreenPicture>,
    arms_background: Option<ScreenPicture>,
    /// Face patches per pain level, in [`face::Expression::picture_index`]
    /// order.
    faces: Vec<[Option<ScreenPicture>; 8]>,
    god_face: Option<ScreenPicture>,
    dead_face: Option<ScreenPicture>,
    tall_digits: [Option<ScreenPicture>; 10],
    short_digits: [Option<ScreenPicture>; 10],
    gray_digits: [Option<ScreenPicture>; 10],
    percent: Option<ScreenPicture>,
    keys: [Option<ScreenPicture>; 6],
    health_icon: Option<ScreenPicture>,
    armor_icon: Option<ScreenPicture>,
    ammo_icons: [Option<ScreenPicture>; 4],
    font: ScreenFont,
}

impl HudArt {
    pub(crate) fn new(pictures: &ScreenPictures) -> Self {
        Self {
            status_bar: picture(pictures, "STBAR"),
            arms_background: picture(pictures, "STARMS"),
            faces: (0..face::pain_level_count())
                .map(|level| {
                    expression_picture_names(level)
                        .map(|name| picture(pictures, &name))
                })
                .collect(),
            god_face: picture(pictures, GOD_PICTURE),
            dead_face: picture(pictures, DEAD_PICTURE),
            tall_digits: digits(pictures, "STTNUM"),
            short_digits: digits(pictures, "STYSNUM"),
            gray_digits: digits(pictures, "STGNUM"),
            percent: picture(pictures, "STTPRCNT"),
            keys: std::array::from_fn(|index| {
                picture(pictures, &format!("STKEYS{index}"))
            }),
            health_icon: picture(pictures, "STIMA0"),
            armor_icon: picture(pictures, "ARM1A0"),
            ammo_icons: ["CLIPA0", "SHELA0", "CELLA0", "ROCKA0"]
                .map(|name| picture(pictures, name)),
            font: pictures.font(),
        }
    }

    /// Appends the classic status-bar field arrangement to the screen pass.
    pub(crate) fn append_status_bar(
        &self,
        output: &mut Vec<ScreenSprite>,
        screen_width: f32,
        inventory: PlayerInventory,
        player: &PlayerBody,
        face: Face,
    ) {
        let scale = (screen_width / STATUS_BAR_WIDTH).min(1.0);
        let left = (screen_width - STATUS_BAR_WIDTH * scale) * 0.5;
        let mut painter = Painter {
            output,
            origin: [left, STATUS_BAR_TOP],
            layout_top: STATUS_BAR_TOP,
            scale,
        };
        let bar_left = self.status_bar.map_or(0.0, status_bar_left);
        painter.picture(self.status_bar, bar_left, STATUS_BAR_TOP);
        painter.picture(self.arms_background, 104.0, STATUS_BAR_TOP);
        painter.picture(self.face_picture(face), 143.0, STATUS_BAR_TOP);

        let red = Digits::new(&self.tall_digits);
        if let Some(ammo) = ready_ammo(inventory) {
            painter.number(red, ammo, 44.0, 171.0);
        }
        painter.number(red, inventory.health(), 90.0, 171.0);
        painter.picture(self.percent, 90.0, 171.0);
        painter.number(red, inventory.armor(), 221.0, 171.0);
        painter.picture(self.percent, 221.0, 171.0);

        self.paint_arms(&mut painter, inventory);
        self.paint_status_bar_keys(&mut painter, player);
        self.paint_ammo_table(&mut painter, inventory);
    }

    fn paint_arms(
        &self,
        painter: &mut Painter<'_>,
        inventory: PlayerInventory,
    ) {
        for (index, (number, weapon)) in (2_usize..=7).zip(ARMS).enumerate() {
            let digits = if inventory.owns_weapon(weapon) {
                &self.short_digits
            } else {
                &self.gray_digits
            };
            painter.picture(
                digits.get(number).copied().flatten(),
                110.0 + (index % 3) as f32 * 12.0,
                172.0 + (index / 3) as f32 * 10.0,
            );
        }
    }

    fn paint_status_bar_keys(
        &self,
        painter: &mut Painter<'_>,
        player: &PlayerBody,
    ) {
        for (row, color) in STATUS_BAR_KEY_COLORS.into_iter().enumerate() {
            let key = held_key(player, color)
                .and_then(|item| self.key_picture(color, item));
            painter.picture(key, 239.0, 171.0 + row as f32 * 10.0);
        }
    }

    fn paint_ammo_table(
        &self,
        painter: &mut Painter<'_>,
        inventory: PlayerInventory,
    ) {
        let yellow = Digits::new(&self.short_digits);
        for (row, kind) in AMMO.into_iter().enumerate() {
            let y = 173.0 + row as f32 * 6.0;
            painter.number(yellow, inventory.ammo(kind), 288.0, y);
            painter.number(yellow, inventory.max_ammo(kind), 314.0, y);
        }
    }

    /// Appends a compact, icon-labeled block in the bottom-left corner,
    /// used by view-size step 11, and returns its top.
    ///
    /// Ammo stands above health, armor and keys, so messages keep the top.
    pub(crate) fn append_fullscreen(
        &self,
        output: &mut Vec<ScreenSprite>,
        screen_width: f32,
        values: &FullscreenHudValues,
    ) -> f32 {
        let red = Digits {
            size: FULLSCREEN_RED_DIGIT_SIZE,
            ..Digits::new(&self.tall_digits)
        };
        let yellow = Digits::new(&self.short_digits);
        let health = self.readout(self.health_icon, "HP", red, values.health);
        let armor = self.readout(self.armor_icon, "AR", red, values.armor);
        let ammo =
            self.ammo_icons.into_iter().zip(AMMO_LABELS).zip(values.ammo).map(
                |((icon, label), value)| {
                    self.readout(icon, label, yellow, value)
                },
            );

        let armor_left = health.width() + READOUT_GAP;
        let keys_left = armor_left + armor.width() + ARMOR_TO_KEYS_GAP;
        let status_row_width = keys_left + self.key_row_width();
        let ammo_row_width =
            ammo.clone().map(|readout| readout.width()).sum::<f32>()
                + 3.0 * READOUT_GAP;
        let content_width = status_row_width.max(ammo_row_width);
        let scale = ((screen_width - 4.0 * FULLSCREEN_HUD_MARGIN).max(0.0)
            / content_width)
            .min(1.0);
        if scale <= 0.0 {
            return SCREEN_HEIGHT;
        }

        let ammo_row = Row {
            top: 0.0,
            height: ammo
                .clone()
                .map(|readout| readout.height())
                .fold(0.0, f32::max),
        };
        let status_row = Row {
            top: ammo_row.height + ROW_GAP,
            height: health.height().max(armor.height()),
        };
        let bottom = status_row.top + status_row.height;
        let hud_top = SCREEN_HEIGHT - FULLSCREEN_HUD_MARGIN - bottom * scale;
        let mut painter = Painter {
            output,
            origin: [FULLSCREEN_HUD_MARGIN * 2.0, hud_top],
            layout_top: 0.0,
            scale,
        };

        painter.readout(health, 0.0, status_row.top, status_row);
        painter.readout(armor, armor_left, status_row.top, status_row);
        self.paint_fullscreen_keys(
            &mut painter,
            values.keys,
            keys_left,
            status_row,
        );
        let mut left = 0.0;
        for readout in ammo {
            let mark_top = ammo_row.centered(readout.mark.height());
            painter.readout(readout, left, mark_top, ammo_row);
            left += readout.width() + READOUT_GAP;
        }
        hud_top
    }

    fn paint_fullscreen_keys(
        &self,
        painter: &mut Painter<'_>,
        keys: [Option<KeyItem>; 3],
        mut left: f32,
        row: Row,
    ) {
        for (color, item) in FULLSCREEN_KEY_COLORS.into_iter().zip(keys) {
            let Some(key) = item.and_then(|item| self.key_picture(color, item))
            else {
                continue;
            };
            painter.icon(key, left, row.centered(f32::from(key.height)));
            left += f32::from(key.width) + KEY_GAP;
        }
    }

    /// The width of three keys, whether held or not.
    fn key_row_width(&self) -> f32 {
        let widest = self
            .keys
            .iter()
            .flatten()
            .map(|key| f32::from(key.width))
            .fold(8.0, f32::max);
        3.0 * widest + 2.0 * KEY_GAP
    }

    fn readout<'a>(
        &'a self,
        icon: Option<ScreenPicture>,
        label: &'static str,
        digits: Digits<'a>,
        value: u16,
    ) -> Readout<'a> {
        let mark = icon.map_or(Mark::Label(label, &self.font), Mark::Icon);
        Readout { mark, digits, value }
    }

    fn key_picture(
        &self,
        color: KeyColor,
        item: KeyItem,
    ) -> Option<ScreenPicture> {
        self.keys.get(key_patch_index(color, item)).copied().flatten()
    }

    fn face_picture(&self, face: Face) -> Option<ScreenPicture> {
        match face {
            Face::Expression { expression, pain_level } => *self
                .faces
                .get(usize::from(pain_level))?
                .get(expression.picture_index())?,
            Face::God => self.god_face,
            Face::Dead => self.dead_face,
        }
    }
}

/// Draws HUD widgets at layout positions, scaled into the screen.
struct Painter<'a> {
    output: &'a mut Vec<ScreenSprite>,
    /// Where layout column 0 at `layout_top` lands on the screen.
    origin: [f32; 2],
    layout_top: f32,
    scale: f32,
}

impl Painter<'_> {
    fn at(&self, x: f32, y: f32) -> [f32; 2] {
        [
            self.origin[0] + x * self.scale,
            self.origin[1] + (y - self.layout_top) * self.scale,
        ]
    }

    /// Draws a picture whose own offset counts, as `V_DrawPatch` does.
    fn picture(&mut self, picture: Option<ScreenPicture>, x: f32, y: f32) {
        let position = self.at(x, y);
        self.output.extend(
            picture.map(|picture| picture.sprite_at(position, self.scale)),
        );
    }

    /// Draws a picture with its top-left corner at the position.
    fn icon(&mut self, icon: ScreenPicture, left: f32, top: f32) {
        let [x, y] = self.at(left, top);
        let offset = icon.offset.map(|offset| f32::from(offset) * self.scale);
        self.output
            .push(icon.sprite_at([x + offset[0], y + offset[1]], self.scale));
    }

    fn label(&mut self, text: &str, font: &ScreenFont, left: f32, top: f32) {
        let [x, y] = self.at(left, top);
        let scale = self.scale;
        self.output.extend(font.layout(text, [x, y]).into_iter().map(
            |mut sprite| {
                sprite.position = [
                    x + (sprite.position[0] - x) * scale,
                    y + (sprite.position[1] - y) * scale,
                ];
                sprite.scale = [scale, scale];
                sprite
            },
        ));
    }

    fn readout(
        &mut self,
        readout: Readout<'_>,
        left: f32,
        mark_top: f32,
        row: Row,
    ) {
        match readout.mark {
            Mark::Icon(icon) => self.icon(icon, left, mark_top),
            Mark::Label(text, font) => self.label(text, font, left, mark_top),
        }
        self.number(
            readout.digits,
            readout.value,
            readout.right(left),
            row.centered(readout.digits.height()),
        );
    }

    /// Draws a right-aligned number without leading zeros.
    fn number(&mut self, digits: Digits<'_>, value: u16, right: f32, top: f32) {
        let [right, top] = self.at(right, top);
        let scale = digits.size * self.scale;
        let digit_width = f32::from(digits.cell[0]) * scale;
        let value = value % 10_u16.pow(u32::from(NUMBER_PLACES));
        for places_left in (1..=NUMBER_PLACES).rev() {
            let place_value = 10_u16.pow(u32::from(places_left - 1));
            if value < place_value && places_left > 1 {
                continue;
            }
            let digit = usize::from(value / place_value % 10);
            if let Some(picture) = digits.pictures.get(digit).copied().flatten()
            {
                let left = right - f32::from(places_left) * digit_width;
                self.output.push(picture.sprite_at([left, top], scale));
            }
        }
    }
}

/// One set of digit pictures at one size.
#[derive(Clone, Copy)]
struct Digits<'a> {
    pictures: &'a [Option<ScreenPicture>; 10],
    /// Width and height of the zero, which every digit takes up.
    cell: [u16; 2],
    size: f32,
}

impl<'a> Digits<'a> {
    fn new(pictures: &'a [Option<ScreenPicture>; 10]) -> Self {
        let [zero, ..] = pictures;
        Self {
            pictures,
            cell: zero.map_or([8, 8], |zero| [zero.width, zero.height]),
            size: 1.0,
        }
    }

    fn number_width(self) -> f32 {
        f32::from(NUMBER_PLACES) * (f32::from(self.cell[0]) * self.size)
    }

    fn height(self) -> f32 {
        f32::from(self.cell[1]) * self.size
    }
}

/// What tells the fullscreen HUD's numbers apart: the pickup's icon, or a
/// text label when the WAD lacks it.
#[derive(Clone, Copy)]
enum Mark<'a> {
    Icon(ScreenPicture),
    Label(&'static str, &'a ScreenFont),
}

impl Mark<'_> {
    fn width(self) -> f32 {
        match self {
            Self::Icon(icon) => f32::from(icon.width),
            Self::Label(text, font) => font.measure_width(text),
        }
    }

    fn height(self) -> f32 {
        match self {
            Self::Icon(icon) => f32::from(icon.height),
            Self::Label(_, font) => f32::from(font.line_height()),
        }
    }
}

/// A marked number of the fullscreen HUD.
#[derive(Clone, Copy)]
struct Readout<'a> {
    mark: Mark<'a>,
    digits: Digits<'a>,
    value: u16,
}

impl Readout<'_> {
    /// The right edge of a readout that starts at `left`.
    fn right(self, left: f32) -> f32 {
        left + self.mark.width()
            + MARK_TO_NUMBER_GAP
            + self.digits.number_width()
    }

    fn width(self) -> f32 {
        self.right(0.0)
    }

    fn height(self) -> f32 {
        self.mark.height().max(self.digits.height())
    }
}

#[derive(Clone, Copy)]
struct Row {
    top: f32,
    height: f32,
}

impl Row {
    /// The top of an item centred in the row.
    fn centered(self, item_height: f32) -> f32 {
        self.top + (self.height - item_height) * 0.5
    }
}

/// A wider STBAR keeps the classic 320 columns in its middle.
fn status_bar_left(status_bar: ScreenPicture) -> f32 {
    (STATUS_BAR_WIDTH - f32::from(status_bar.width)) * 0.5
}

/// The ammunition the ready weapon uses, for the large counter; none for
/// melee weapons. Source: `w_ready` in `ST_createWidgets`.
fn ready_ammo(inventory: PlayerInventory) -> Option<u16> {
    let kind = inventory.ready_weapon().ammo_type()?;
    Some(inventory.ammo(kind))
}

/// The key of a color the player holds, the skull before the card.
fn held_key(player: &PlayerBody, color: KeyColor) -> Option<KeyItem> {
    [KeyItem::Skull, KeyItem::Card]
        .into_iter()
        .find(|&item| player.has_keys_for(KeyLock::Color { color, item }))
}

fn digits(
    pictures: &ScreenPictures,
    prefix: &str,
) -> [Option<ScreenPicture>; 10] {
    std::array::from_fn(|digit| picture(pictures, &format!("{prefix}{digit}")))
}

fn picture(pictures: &ScreenPictures, name: &str) -> Option<ScreenPicture> {
    LumpName::parse(name).ok().and_then(|name| pictures.get(name))
}

/// Patch order follows Doom's card array: blue, yellow, red, then skulls.
fn key_patch_index(color: KeyColor, item: KeyItem) -> usize {
    let color_index = match color {
        KeyColor::Blue => 0,
        KeyColor::Yellow => 1,
        KeyColor::Red => 2,
    };
    color_index + if item == KeyItem::Skull { 3 } else { 0 }
}

#[cfg(test)]
mod recorded;

#[cfg(test)]
mod tests {
    use redlink_engine::KeyItem;
    use redlink_resources::LumpName;

    use super::{FullscreenHudValues, HudArt, status_bar_left};
    use crate::screen::{ScreenPicture, ScreenPictures};

    #[test]
    fn the_fullscreen_hud_sits_in_the_bottom_left_corner_clear_of_messages() {
        let picture = |image, width, height| ScreenPicture {
            image,
            width,
            height,
            offset: [0, 0],
        };
        let mut named = Vec::new();
        for digit in 0..10 {
            named.push((format!("STTNUM{digit}"), picture(1, 14, 16)));
            named.push((format!("STYSNUM{digit}"), picture(2, 4, 6)));
        }
        for name in ["STIMA0", "ARM1A0", "CLIPA0", "SHELA0", "CELLA0"] {
            named.push((name.to_owned(), picture(3, 12, 14)));
        }
        named.push(("STKEYS0".to_owned(), picture(3, 12, 14)));
        let heights = [0.0, 16.0, 6.0, 14.0];
        let pictures = ScreenPictures::new(
            named
                .into_iter()
                .map(|(name, picture)| {
                    (LumpName::parse(&name).unwrap(), picture)
                })
                .collect(),
            None,
        );
        let values = FullscreenHudValues {
            health: 100,
            armor: 0,
            ammo: [50, 0, 0, 0],
            keys: [Some(KeyItem::Card), None, None],
        };
        for width in [320.0, 427.0] {
            let mut sprites = Vec::new();
            let hud_top = HudArt::new(&pictures).append_fullscreen(
                &mut sprites,
                width,
                &values,
            );
            assert!(!sprites.is_empty());
            let tops = sprites.iter().map(|sprite| sprite.position[1]);
            let bottoms = sprites.iter().map(|sprite| {
                let height = heights[sprite.image as usize];
                sprite.position[1] + height * sprite.scale[1]
            });
            let top = tops.fold(f32::MAX, f32::min);
            let bottom = bottoms.fold(0.0, f32::max);
            assert!((bottom - 196.0).abs() < 0.01, "{width}: {bottom}");
            assert!((top - hud_top).abs() < 14.0, "{width}: {hud_top}");
            assert!(hud_top <= top, "{width}: {hud_top}");
            assert!(top > 150.0, "{width}: {top}");
            assert!(sprites.iter().all(|sprite| sprite.position[0] >= 8.0));
        }
    }

    #[test]
    fn a_wide_status_bar_is_centred_on_the_classic_columns() {
        let status_bar = |width| ScreenPicture {
            image: 0,
            width,
            height: 32,
            offset: [0, 0],
        };
        assert_eq!(status_bar_left(status_bar(320)), 0.0);
        assert_eq!(status_bar_left(status_bar(576)), -128.0);
    }
}
