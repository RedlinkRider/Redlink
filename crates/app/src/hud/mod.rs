//! Doom's status-bar patch layout, adapted from the mounted IWAD.

use redlink_engine::{
    AmmoType, KeyColor, KeyItem, KeyLock, PlayerBody, PlayerInventory,
    WeaponType,
};
use redlink_render::{ScreenShade, ScreenSprite};
use redlink_resources::{LumpName, Namespace, ResourceStore};

use crate::screen::{ScreenFont, ScreenPicture, ScreenPictures};

pub(crate) mod face;

use face::{DEAD_PICTURE, Face, GOD_PICTURE, expression_picture_names};

pub(crate) const STATUS_BAR_TOP: f32 = 168.0;
const STATUS_BAR_WIDTH: f32 = 320.0;
pub(crate) const SCREEN_HEIGHT: f32 = 200.0;
/// Gap between the mini HUD and the bottom edge; twice this to the left.
const MINI_HUD_MARGIN: f32 = 4.0;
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

/// IWAD artwork used by the status-bar composition.
/// The key colours of the mini HUD, left to right.
const MINI_KEY_COLORS: [KeyColor; 3] =
    [KeyColor::Blue, KeyColor::Yellow, KeyColor::Red];

/// What the mini HUD shows: the numbers and the key held of each colour.
pub(crate) struct MiniHudValues {
    health: u16,
    armor: u16,
    /// Bullets, shells, cells and rockets.
    ammo: [u16; 4],
    keys: [Option<KeyItem>; 3],
}

impl MiniHudValues {
    pub(crate) fn new(inventory: PlayerInventory, player: &PlayerBody) -> Self {
        let held =
            |color, item| player.has_keys_for(KeyLock::Color { color, item });
        Self {
            health: inventory.health(),
            armor: inventory.armor(),
            ammo: MINI_AMMO.map(|kind| inventory.ammo(kind)),
            keys: MINI_KEY_COLORS.map(|color| {
                [KeyItem::Skull, KeyItem::Card]
                    .into_iter()
                    .find(|&item| held(color, item))
            }),
        }
    }
}

/// The ammo types of the mini HUD, left to right.
const MINI_AMMO: [AmmoType; 4] =
    [AmmoType::Bullets, AmmoType::Shells, AmmoType::Cells, AmmoType::Rockets];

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
    mini_font: ScreenFont,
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
            mini_font: pictures.font(),
        }
    }

    /// Appends the classic status-bar field arrangement to the screen pass.
    pub(crate) fn append(
        &self,
        output: &mut Vec<ScreenSprite>,
        screen_width: f32,
        inventory: PlayerInventory,
        player: &PlayerBody,
        face: Face,
    ) {
        let scale = (screen_width / STATUS_BAR_WIDTH).min(1.0);
        let left = (screen_width - STATUS_BAR_WIDTH * scale) * 0.5;
        let at = |x: f32, y: f32| {
            [left + x * scale, STATUS_BAR_TOP + (y - STATUS_BAR_TOP) * scale]
        };
        self.push(
            output,
            self.status_bar,
            at(self.status_bar.map_or(0.0, status_bar_left), STATUS_BAR_TOP),
            scale,
        );
        self.push(
            output,
            self.arms_background,
            at(104.0, STATUS_BAR_TOP),
            scale,
        );
        self.push(
            output,
            self.face_picture(face),
            at(143.0, STATUS_BAR_TOP),
            scale,
        );

        if let Some(ammo) = ready_ammo(inventory) {
            append_number(
                output,
                &self.tall_digits,
                ammo,
                left + 44.0 * scale,
                STATUS_BAR_TOP + (171.0 - STATUS_BAR_TOP) * scale,
                3,
                scale,
            );
        }
        append_number(
            output,
            &self.tall_digits,
            inventory.health(),
            left + 90.0 * scale,
            STATUS_BAR_TOP + (171.0 - STATUS_BAR_TOP) * scale,
            3,
            scale,
        );
        self.push(output, self.percent, at(90.0, 171.0), scale);
        append_number(
            output,
            &self.tall_digits,
            inventory.armor(),
            left + 221.0 * scale,
            STATUS_BAR_TOP + (171.0 - STATUS_BAR_TOP) * scale,
            3,
            scale,
        );
        self.push(output, self.percent, at(221.0, 171.0), scale);

        for (index, (number, weapon)) in (2_u8..=7).zip(ARMS).enumerate() {
            let picture = if inventory.owns_weapon(weapon) {
                self.short_digits.get(usize::from(number)).copied().flatten()
            } else {
                self.gray_digits.get(usize::from(number)).copied().flatten()
            };
            self.push(
                output,
                picture,
                at(
                    110.0 + (index % 3) as f32 * 12.0,
                    172.0 + (index / 3) as f32 * 10.0,
                ),
                scale,
            );
        }

        for (row, color) in [KeyColor::Red, KeyColor::Blue, KeyColor::Yellow]
            .into_iter()
            .enumerate()
        {
            let card = player
                .has_keys_for(KeyLock::Color { color, item: KeyItem::Card });
            let skull = player
                .has_keys_for(KeyLock::Color { color, item: KeyItem::Skull });
            let item = if skull {
                Some(KeyItem::Skull)
            } else if card {
                Some(KeyItem::Card)
            } else {
                None
            };
            let Some(item) = item else {
                continue;
            };
            let index = key_patch_index(color, item);
            self.push(
                output,
                self.keys.get(index).copied().flatten(),
                at(239.0, 171.0 + row as f32 * 10.0),
                scale,
            );
        }

        for (kind, y) in [
            (AmmoType::Bullets, 173.0),
            (AmmoType::Shells, 179.0),
            (AmmoType::Cells, 185.0),
            (AmmoType::Rockets, 191.0),
        ] {
            append_number(
                output,
                &self.short_digits,
                inventory.ammo(kind),
                left + 288.0 * scale,
                STATUS_BAR_TOP + (y - STATUS_BAR_TOP) * scale,
                3,
                scale,
            );
            append_number(
                output,
                &self.short_digits,
                inventory.max_ammo(kind),
                left + 314.0 * scale,
                STATUS_BAR_TOP + (y - STATUS_BAR_TOP) * scale,
                3,
                scale,
            );
        }
    }

    /// Appends a compact, icon-labeled block in the bottom-left corner,
    /// used by view-size step 11, and returns its top.
    pub(crate) fn append_mini(
        &self,
        output: &mut Vec<ScreenSprite>,
        screen_width: f32,
        values: &MiniHudValues,
    ) -> f32 {
        // Labels for ammo without an icon, in `MINI_AMMO` order.
        let ammo = ["B", "S", "C", "R"];
        let short_digit_width = digit_width(&self.short_digits);
        let ammo_widths: [f32; 4] = std::array::from_fn(|index| {
            let icon_width =
                self.ammo_icons.get(index).copied().flatten().map_or_else(
                    || {
                        self.mini_font.measure_width(
                            ammo.get(index).copied().unwrap_or("?"),
                        )
                    },
                    |icon| f32::from(icon.width),
                );
            icon_width + 5.0 + 3.0 * short_digit_width
        });
        let ammo_row_width =
            ammo_widths.iter().copied().sum::<f32>() + 3.0 * 12.0;

        let red_scale = 0.65;
        let red_digit_width = digit_width(&self.tall_digits) * red_scale;
        let health_mark_width = self.health_icon.map_or_else(
            || self.mini_font.measure_width("HP"),
            |icon| f32::from(icon.width),
        );
        let armor_mark_width = self.armor_icon.map_or_else(
            || self.mini_font.measure_width("AR"),
            |icon| f32::from(icon.width),
        );
        let health_width = health_mark_width + 5.0 + 3.0 * red_digit_width;
        let armor_width = armor_mark_width + 5.0 + 3.0 * red_digit_width;
        let key_icon_width = self
            .keys
            .iter()
            .flatten()
            .map(|icon| f32::from(icon.width))
            .fold(8.0_f32, f32::max);
        let key_row_width = 3.0 * key_icon_width + 2.0 * 6.0;
        let status_row_width =
            health_width + 12.0 + armor_width + 14.0 + key_row_width;
        let content_width = status_row_width.max(ammo_row_width);
        let scale = ((screen_width - 16.0).max(0.0) / content_width).min(1.0);
        if scale <= 0.0 {
            return SCREEN_HEIGHT;
        }

        let red_digit_height = digit_height(&self.tall_digits) * red_scale;
        let health_mark_height = self.health_icon.map_or_else(
            || f32::from(self.mini_font.line_height()),
            |icon| f32::from(icon.height),
        );
        let armor_mark_height = self.armor_icon.map_or_else(
            || f32::from(self.mini_font.line_height()),
            |icon| f32::from(icon.height),
        );
        let status_height =
            health_mark_height.max(armor_mark_height).max(red_digit_height);
        let ammo_digit_height = digit_height(&self.short_digits);
        let ammo_row_height = ammo
            .iter()
            .enumerate()
            .map(|(index, _)| {
                self.ammo_icons.get(index).copied().flatten().map_or_else(
                    || f32::from(self.mini_font.line_height()),
                    |icon| f32::from(icon.height),
                )
            })
            .fold(ammo_digit_height, f32::max);
        // Ammo above the status row, the whole block on the bottom edge, so
        // messages keep the top.
        let ammo_top = 0.0;
        let status_top = ammo_row_height + 8.0;
        let bottom = status_top + status_height;
        let origin = SCREEN_HEIGHT - MINI_HUD_MARGIN - bottom * scale;
        let x = |value: f32| MINI_HUD_MARGIN * 2.0 + value * scale;
        let y = |value: f32| origin + value * scale;

        if let Some(icon) = self.health_icon {
            self.push_icon(output, Some(icon), [x(0.0), y(status_top)], scale);
        } else {
            self.push_mini_label(output, "HP", [x(0.0), y(status_top)], scale);
        }
        append_number(
            output,
            &self.tall_digits,
            values.health,
            x(health_mark_width + 5.0 + 3.0 * red_digit_width),
            y(status_top + (status_height - red_digit_height) * 0.5),
            3,
            red_scale * scale,
        );

        let armor_left = health_width + 12.0;
        if let Some(icon) = self.armor_icon {
            self.push_icon(
                output,
                Some(icon),
                [x(armor_left), y(status_top)],
                scale,
            );
        } else {
            self.push_mini_label(
                output,
                "AR",
                [x(armor_left), y(status_top)],
                scale,
            );
        }
        append_number(
            output,
            &self.tall_digits,
            values.armor,
            x(armor_left + armor_mark_width + 5.0 + 3.0 * red_digit_width),
            y(status_top + (status_height - red_digit_height) * 0.5),
            3,
            red_scale * scale,
        );

        let mut key_x = armor_left + armor_width + 14.0;
        for (color, item) in MINI_KEY_COLORS.into_iter().zip(values.keys) {
            let Some(item) = item else { continue };
            let picture =
                self.keys.get(key_patch_index(color, item)).copied().flatten();
            if let Some(picture) = picture {
                let top = status_top
                    + (status_height - f32::from(picture.height)) * 0.5;
                self.push_icon(
                    output,
                    Some(picture),
                    [x(key_x), y(top)],
                    scale,
                );
                key_x += f32::from(picture.width) + 6.0;
            }
        }

        let mut ammo_x = 0.0;
        for (index, label) in ammo.into_iter().enumerate() {
            let icon = self.ammo_icons.get(index).copied().flatten();
            let marker_width = icon.map_or_else(
                || self.mini_font.measure_width(label),
                |picture| f32::from(picture.width),
            );
            let marker_height = icon.map_or_else(
                || f32::from(self.mini_font.line_height()),
                |picture| f32::from(picture.height),
            );
            if let Some(icon) = icon {
                self.push_icon(
                    output,
                    Some(icon),
                    [
                        x(ammo_x),
                        y(ammo_top + (ammo_row_height - marker_height) * 0.5),
                    ],
                    scale,
                );
            } else {
                self.push_mini_label(
                    output,
                    label,
                    [
                        x(ammo_x),
                        y(ammo_top + (ammo_row_height - marker_height) * 0.5),
                    ],
                    scale,
                );
            }
            let number_right =
                ammo_x + marker_width + 5.0 + 3.0 * short_digit_width;
            append_number(
                output,
                &self.short_digits,
                values.ammo.get(index).copied().unwrap_or(0),
                x(number_right),
                y(ammo_top + (ammo_row_height - ammo_digit_height) * 0.5),
                3,
                scale,
            );
            ammo_x += ammo_widths.get(index).copied().unwrap_or(0.0) + 12.0;
        }
        origin
    }

    fn push_mini_label(
        &self,
        output: &mut Vec<ScreenSprite>,
        label: &str,
        top_left: [f32; 2],
        scale: f32,
    ) {
        output.extend(self.mini_font.layout(label, top_left).into_iter().map(
            |mut sprite| {
                sprite.position = [
                    top_left[0] + (sprite.position[0] - top_left[0]) * scale,
                    top_left[1] + (sprite.position[1] - top_left[1]) * scale,
                ];
                sprite.scale = [scale, scale];
                sprite
            },
        ));
    }

    fn push_icon(
        &self,
        output: &mut Vec<ScreenSprite>,
        picture: Option<ScreenPicture>,
        top_left: [f32; 2],
        scale: f32,
    ) {
        let Some(picture) = picture else { return };
        self.push(
            output,
            Some(picture),
            [
                top_left[0] + f32::from(picture.offset[0]) * scale,
                top_left[1] + f32::from(picture.offset[1]) * scale,
            ],
            scale,
        );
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

    fn push(
        &self,
        output: &mut Vec<ScreenSprite>,
        picture: Option<ScreenPicture>,
        draw_at: [f32; 2],
        scale: f32,
    ) {
        if let Some(picture) = picture {
            output.push(ScreenSprite {
                image: picture.image,
                position: [
                    draw_at[0] - f32::from(picture.offset[0]) * scale,
                    draw_at[1] - f32::from(picture.offset[1]) * scale,
                ],
                scale: [scale, scale],
                shade: ScreenShade::Plain,
                framed: false,
            });
        }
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

fn append_number(
    output: &mut Vec<ScreenSprite>,
    digits: &[Option<ScreenPicture>; 10],
    value: u16,
    right: f32,
    y: f32,
    places: u32,
    scale: f32,
) {
    let digit_width = digits
        .first()
        .and_then(|picture| *picture)
        .map_or(8.0, |picture| f32::from(picture.width))
        * scale;
    let mut divisor = 10_u16.pow(places.saturating_sub(1));
    let mut leading = true;
    for place in 0..places {
        let digit = usize::from((value / divisor) % 10);
        if digit != 0 || !leading || place + 1 == places {
            if let Some(picture) = digits.get(digit).copied().flatten() {
                output.push(ScreenSprite {
                    image: picture.image,
                    position: [
                        right
                            - (places - place) as f32 * digit_width
                            - f32::from(picture.offset[0]) * scale,
                        y - f32::from(picture.offset[1]) * scale,
                    ],
                    scale: [scale, scale],
                    shade: ScreenShade::Plain,
                    framed: false,
                });
            }
            leading = false;
        }
        divisor = (divisor / 10).max(1);
    }
}

fn digits(
    pictures: &ScreenPictures,
    prefix: &str,
) -> [Option<ScreenPicture>; 10] {
    std::array::from_fn(|digit| picture(pictures, &format!("{prefix}{digit}")))
}

fn digit_width(digits: &[Option<ScreenPicture>; 10]) -> f32 {
    digits
        .first()
        .and_then(|picture| *picture)
        .map_or(8.0, |picture| f32::from(picture.width))
}

fn digit_height(digits: &[Option<ScreenPicture>; 10]) -> f32 {
    digits
        .first()
        .and_then(|picture| *picture)
        .map_or(8.0, |picture| f32::from(picture.height))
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
mod tests {
    use redlink_engine::KeyItem;
    use redlink_resources::LumpName;

    use super::{HudArt, MiniHudValues, status_bar_left};
    use crate::screen::{ScreenPicture, ScreenPictures};

    #[test]
    fn the_mini_hud_sits_in_the_bottom_left_corner_clear_of_messages() {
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
        let values = MiniHudValues {
            health: 100,
            armor: 0,
            ammo: [50, 0, 0, 0],
            keys: [Some(KeyItem::Card), None, None],
        };
        for width in [320.0, 427.0] {
            let mut sprites = Vec::new();
            let hud_top = HudArt::new(&pictures).append_mini(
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
