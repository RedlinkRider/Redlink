//! The weapon sprite and its flash drawn in the player's view.

use redlink_definitions::actors::ActorClass;
use redlink_engine::{ActorState, PlayerWeapon};
use redlink_render::{
    ScreenShade, ScreenSprite, SurfaceKind, classic_colormap_row,
};
use redlink_resources::{LumpName, Namespace, ResourceStore};

use crate::screen::ScreenPictures;

/// Weapon classes whose pictures are loaded.
pub(crate) const WEAPONS: [ActorClass; 9] = [
    ActorClass::Fist,
    ActorClass::Pistol,
    ActorClass::Shotgun,
    ActorClass::Chaingun,
    ActorClass::RocketLauncher,
    ActorClass::PlasmaRifle,
    ActorClass::Bfg9000,
    ActorClass::Chainsaw,
    ActorClass::SuperShotgun,
];
/// Horizontal weapon position when centered. Source: `sx` of `FRACUNIT`.
const WEAPON_X: f32 = 1.0;
/// The middle of the classic view the weapon layout is written for.
/// Source: `160` and `BASEYCENTER` in `R_DrawPSprite`.
const VIEW_CENTER: [f32; 2] = [160.0, 100.0];
/// Height of the screen, and of the view above the status bar.
const SCREEN_HEIGHT: f32 = 200.0;
const STATUS_BAR_VIEW_HEIGHT: f32 = 168.0;

/// Pictures of every frame the weapons' states show.
pub(crate) fn picture_names(resources: &ResourceStore) -> Vec<LumpName> {
    let mut names = Vec::new();
    for weapon in WEAPONS.iter().filter_map(|class| class.definition().weapon) {
        let states = weapon.states;
        let sequences = [
            Some(states.select),
            Some(states.deselect),
            Some(states.ready),
            Some(states.fire),
            states.flash,
        ];
        for states in sequences.iter().flatten().flat_map(|seq| seq.states) {
            for frame in states.frames.chars() {
                if let Some(name) = picture_name(states.sprite, frame)
                    && resources.find(Namespace::Sprites, name).is_some()
                    && !names.contains(&name)
                {
                    names.push(name);
                }
            }
        }
    }
    names
}

/// The light the weapon is drawn in.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WeaponLight {
    /// The player's sector light level.
    pub(crate) light_level: i32,
    /// Light steps added to it.
    pub(crate) light_steps: i32,
    /// Whether the muzzle flash picture is drawn.
    pub(crate) flash: bool,
    /// The view's fixed colormap row, which replaces any other.
    pub(crate) fixed_colormap: Option<u8>,
    /// Whether the player is invisible, which draws the weapon as fuzz.
    pub(crate) fuzz: bool,
}

/// Appends the weapon and its flash, moved by the offset, in the view of `screen_blocks` on a
/// screen `screen_width` wide: centred, and scaled with a reduced view, as
/// `pspritescale` does. The renderer clips them to the view.
pub(crate) fn append(
    output: &mut Vec<ScreenSprite>,
    pictures: &ScreenPictures,
    weapon: &PlayerWeapon,
    light: WeaponLight,
    [offset_x, offset_y]: [f64; 2],
    screen_width: f32,
    screen_blocks: u8,
) {
    let (draw_at, scale) = weapon_position(
        screen_width,
        screen_blocks,
        [offset_x as f32, offset_y as f32],
    );
    for state in std::iter::once(weapon.state())
        .chain(weapon.flash().filter(|_| light.flash))
    {
        let Some(picture) = frame_picture(pictures, state) else { continue };
        output.push(ScreenSprite {
            image: picture.image,
            position: [
                draw_at[0] - f32::from(picture.offset[0]) * scale,
                draw_at[1] - f32::from(picture.offset[1]) * scale,
            ],
            scale: [scale, scale],
            shade: if light.fuzz {
                ScreenShade::Fuzz
            } else {
                ScreenShade::Colormap(light.fixed_colormap.map_or_else(
                    || {
                        weapon_colormap_row(
                            state.is_bright(),
                            light.light_level,
                            light.light_steps,
                        )
                    },
                    u32::from,
                ))
            },
            framed: false,
        });
    }
}

/// Where a weapon picture's origin is drawn and its scale: classic
/// `R_DrawPSprite` places it relative to the middle of the view, as on a 320
/// by 200 view, scaled by the reduced view's size. The view's middle is
/// above the status bar below `screen_blocks` 11.
fn weapon_position(
    screen_width: f32,
    screen_blocks: u8,
    [offset_x, offset_y]: [f32; 2],
) -> ([f32; 2], f32) {
    let (middle, scale) = if screen_blocks >= 11 {
        (SCREEN_HEIGHT / 2.0, 1.0)
    } else {
        (STATUS_BAR_VIEW_HEIGHT / 2.0, f32::from(screen_blocks) / 10.0)
    };
    let [center_x, center_y] = VIEW_CENTER;
    (
        [
            screen_width / 2.0 + (WEAPON_X + offset_x - center_x) * scale,
            middle + (offset_y - center_y) * scale,
        ],
        scale,
    )
}

/// The weapon's colormap row: the brightest of its light level, as for a
/// wall right in front of the view, or the full-bright row for a bright
/// state. Source: `R_DrawPlayerSprites`, `R_DrawPSprite`.
fn weapon_colormap_row(
    bright: bool,
    light_level: i32,
    light_steps: i32,
) -> u32 {
    if bright {
        return 0;
    }
    classic_colormap_row(light_level, light_steps, SurfaceKind::Wall, 0.0)
}

fn frame_picture(
    pictures: &ScreenPictures,
    state: ActorState,
) -> Option<crate::screen::ScreenPicture> {
    let (sprite, frame) = state.sprite_frame()?;
    pictures.get(picture_name(sprite, frame)?)
}

fn picture_name(sprite: &str, frame: char) -> Option<LumpName> {
    LumpName::parse(&format!("{sprite}{frame}0")).ok()
}

#[cfg(test)]
mod tests;
