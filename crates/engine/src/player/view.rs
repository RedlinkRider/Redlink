//! What the player sees: the eye's height, the view of a dead player and
//! the palette and colormap the view is drawn with.

use std::f64::consts::TAU;

use super::{PLAYER_EYE_HEIGHT, PlayerBody, TIC_RATE};
use crate::compat::CompatibilityProfile;
use crate::level::{MapPoint, PositionCheck};

/// Lowest the view height recovers from, half the standing height.
const MIN_VIEW_HEIGHT: f64 = PLAYER_EYE_HEIGHT / 2.0;
/// Speed-up per tic of the view height's recovery. Source: `P_CalcHeight`.
const VIEW_HEIGHT_RECOVERY: f64 = 0.25;
/// Most bob, in squared map units per tic, so the view rises and falls by at
/// most half of it. Source: `MAXBOB`.
const MAX_BOB: f64 = 16.0;
/// Level tics per view bob cycle. Source: `FINEANGLES / 20` per tic.
const VIEW_BOB_PERIOD_TICS: f64 = 20.0;
/// Closest the eye may come to the ceiling. Source: `P_CalcHeight`.
const VIEW_CEILING_GAP: f64 = 4.0;
/// Closest the eye may come to the floor, even where the ceiling meets it.
const VIEW_FLOOR_GAP: f64 = 1.0;
/// View height a dead player's view sinks to. Source: `P_DeathThink`.
const DEAD_VIEW_HEIGHT: f64 = 6.0;
/// Turn per tic of a dead player toward the killer. Source: `ANG5`.
const DEATH_TURN_RADIANS: f64 = 5.0 * std::f64::consts::PI / 180.0;
/// The red palettes, from PLAYPAL 1. Source: `STARTREDPALS`, `NUMREDPALS`.
const FIRST_RED_PALETTE: u8 = 1;
const RED_PALETTES: u8 = 8;
/// The gold palettes, from PLAYPAL 9. Source: `STARTBONUSPALS`.
const FIRST_BONUS_PALETTE: u8 = 9;
const BONUS_PALETTES: u8 = 4;
/// The radiation suit's green palette. Source: `RADIATIONPAL`.
const RADIATION_PALETTE: u8 = 13;
/// Red count a fresh berserk shows, fading by one every 64 tics.
const BERSERK_FADE_START: u16 = 12;
const BERSERK_FADE_SHIFT: u32 = 6;
/// Power tics left below which its palette or colormap blinks. Source:
/// `4*32`.
const POWER_WARNING_TICS: u16 = 4 * 32;
/// The blink of a running-out power: on for 8 tics in 16.
const POWER_BLINK_TICS: u16 = 8;
/// The COLORMAP rows of invulnerability, the inverse greys, and of light
/// amplification, the brightest but one. Source: `INVERSECOLORMAP`.
const INVERSE_COLORMAP: u8 = 32;
const LIGHT_AMPLIFICATION_COLORMAP: u8 = 1;
/// The smallest nonzero fixed-point view height change.
const FRACTION_UNIT: f64 = 1.0 / 65536.0;

/// How strongly the view shows the red and gold tints, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TintStrength {
    /// The red of damage and of a fresh berserk.
    pub damage: f64,
    /// The gold of pickups.
    pub pickup: f64,
}

impl TintStrength {
    /// Show damage and pickup tints at their original strength.
    pub const FULL: Self = Self { damage: 1.0, pickup: 1.0 };
}

impl PlayerBody {
    /// A dead player's view sinks toward the floor and turns toward the
    /// killer; the pain flash fades only once the view faces it. Source:
    /// `P_DeathThink`.
    pub(super) fn death_think(&mut self) {
        self.view_height = (self.view_height - 1.0).max(DEAD_VIEW_HEIGHT);
        self.view_height_change = 0.0;
        let Some(killer) = self.attacker else {
            self.damage_count = self.damage_count.saturating_sub(1);
            return;
        };
        let toward =
            (killer.y - self.position.y).atan2(killer.x - self.position.x);
        let delta = (toward - self.yaw_radians).rem_euclid(TAU);
        self.tic_turn_radians =
            if delta < DEATH_TURN_RADIANS || delta > TAU - DEATH_TURN_RADIANS {
                self.damage_count = self.damage_count.saturating_sub(1);
                if delta > std::f64::consts::PI { delta - TAU } else { delta }
            } else if delta < std::f64::consts::PI {
                DEATH_TURN_RADIANS
            } else {
                -DEATH_TURN_RADIANS
            };
        self.yaw_radians += self.tic_turn_radians;
    }

    /// Fades the pain and pickup flashes of a living player by one tic.
    pub(crate) fn fade_flashes(&mut self) {
        if self.is_alive() {
            self.damage_count = self.damage_count.saturating_sub(1);
            self.bonus_count = self.bonus_count.saturating_sub(1);
        }
    }

    /// Moves the view height by its change and speeds the change up, so a
    /// squatted or stepped-up view rises back to standing height. Source:
    /// `P_CalcHeight`.
    pub(super) fn settle_view_height(&mut self) {
        self.view_height += self.view_height_change;
        if self.view_height > PLAYER_EYE_HEIGHT {
            self.view_height = PLAYER_EYE_HEIGHT;
            self.view_height_change = 0.0;
        }
        if self.view_height < MIN_VIEW_HEIGHT {
            self.view_height = MIN_VIEW_HEIGHT;
            if self.view_height_change <= 0.0 {
                self.view_height_change = FRACTION_UNIT;
            }
        }
        if self.view_height_change != 0.0 {
            self.view_height_change += VIEW_HEIGHT_RECOVERY;
            if self.view_height_change == 0.0 {
                self.view_height_change = FRACTION_UNIT;
            }
        }
    }

    /// Sets the view's bob from the momentum, under Boom rules only from the
    /// part the player's own moves gave it. Source: `P_CalcHeight`.
    pub(super) fn update_bob(&mut self, profile: CompatibilityProfile) {
        let momentum = if profile.view_bobs_by_own_thrust() {
            self.own_velocity.scale(1.0 / TIC_RATE)
        } else {
            self.momentum()
        };
        self.bob = (momentum.dot(momentum) / 4.0).min(MAX_BOB);
    }

    /// Places the drawn eye at the view height, bobbing on the ground, between
    /// the floor and ceiling of `bounds`. Source: `P_CalcHeight`.
    pub(super) fn update_view_z(
        &mut self,
        bounds: PositionCheck,
        level_tics: u32,
    ) {
        let bob = if self.grounded {
            let turns = f64::from(level_tics) / VIEW_BOB_PERIOD_TICS;
            self.bob / 2.0 * (turns * TAU).sin()
        } else {
            0.0
        };
        let eye_z = |bob: f64| {
            (self.feet_z + self.view_height + bob)
                .min(bounds.ceiling_z - VIEW_CEILING_GAP)
                .max(bounds.floor_z + VIEW_FLOOR_GAP)
        };
        self.view_z = eye_z(bob);
        self.view_bob = self.view_z - eye_z(0.0);
    }

    #[must_use]
    /// Horizontal position and absolute eye height in map units.
    /// See the [example](Self).
    pub fn eye_position(self) -> (MapPoint, f64) {
        (self.position, self.feet_z + self.view_height)
    }

    /// Height of the eye this tic, with the view's bob. Source: `viewz`.
    pub(crate) const fn view_z(&self) -> f64 {
        self.view_z
    }

    /// Position, eye height and yaw to draw between tics: the last tic's
    /// movement and keyboard turn, shown in part as far as `alpha` of the
    /// next tic has elapsed. Mouse turning is already in the yaw, so it is
    /// never delayed.
    ///
    /// ```
    /// # mod room { include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/support/room.rs")); }
    /// use redlink_engine::PlayerCommand;
    ///
    /// let mut world = room::world()?;
    /// world.tick(PlayerCommand { forward: 1.0, ..Default::default() }, false);
    /// let player = world.body();
    /// let (start, ..) = player.view_pose(0.0);
    /// let (halfway, ..) = player.view_pose(0.5);
    /// let (now, eye_z, yaw) = player.view_pose(1.0);
    /// assert!(start.x < halfway.x && halfway.x < now.x);
    /// assert_eq!((now, yaw), (player.position(), player.yaw_radians()));
    ///
    /// // With the bob turned off, the eye stays at its height.
    /// let (_, steady_z, _) = player.view_pose_with_bob(0.0, 1.0);
    /// println!("eye at {eye_z}, or {steady_z} without the bob");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn view_pose(self, alpha: f64) -> (MapPoint, f64, f64) {
        self.view_pose_with_bob(1.0, alpha)
    }

    /// [`Self::view_pose`] with the view's bob scaled by `bob`, which only
    /// changes what is drawn. See the [example](Self::view_pose).
    #[must_use]
    pub fn view_pose_with_bob(
        self,
        bob: f64,
        alpha: f64,
    ) -> (MapPoint, f64, f64) {
        let position = self.position;
        let removed = 1.0 - bob;
        let start_z = self.tic_start_view_z - self.tic_start_view_bob * removed;
        let eye_z = self.view_z - self.view_bob * removed;
        let alpha = alpha.clamp(0.0, 1.0);
        let start = self.tic_start_position;
        (
            MapPoint {
                x: start.x + (position.x - start.x) * alpha,
                y: start.y + (position.y - start.y) * alpha,
            },
            start_z + (eye_z - start_z) * alpha,
            self.yaw_radians - self.tic_turn_radians * (1.0 - alpha),
        )
    }

    /// The COLORMAP row the whole view is drawn with whatever its light: the
    /// inverse greys under invulnerability, otherwise near full brightness
    /// under light amplification, blinking off as either runs out. Source:
    /// `fixedcolormap` in `P_PlayerThink`.
    /// See the [example](crate::PlayerPowers).
    #[must_use]
    pub fn fixed_colormap(&self) -> Option<u8> {
        let powers = self.inventory.powers();
        let (tics, row) = if powers.invulnerability_tics() > 0 {
            (powers.invulnerability_tics(), INVERSE_COLORMAP)
        } else {
            (powers.light_amplification_tics(), LIGHT_AMPLIFICATION_COLORMAP)
        };
        power_showing(tics).then_some(row)
    }

    /// [`Self::fixed_colormap`], but with normal colours near full brightness
    /// until invulnerability ends, without inverse greys or blinking.
    /// See the [example](crate::PlayerPowers).
    #[must_use]
    pub fn fixed_colormap_without_inverse(&self) -> Option<u8> {
        if self.inventory.powers().invulnerability_tics() > 0 {
            Some(LIGHT_AMPLIFICATION_COLORMAP)
        } else {
            self.fixed_colormap()
        }
    }

    /// Whether the weapon is drawn as fuzz: while the player is invisible,
    /// blinking back as invisibility runs out. Source: `R_DrawPSprite`.
    /// See the [example](crate::PlayerPowers).
    #[must_use]
    pub fn weapon_fuzz(&self) -> bool {
        power_showing(self.inventory.powers().invisibility_tics())
    }

    /// The PLAYPAL palette the view is drawn with: red for recent damage or a
    /// fresh berserk, gold for recent pickups, green while a radiation suit
    /// lasts and is not about to run out. Source: `ST_doPaletteStuff`.
    /// See the [example](crate::PlayerPowers).
    #[must_use]
    pub fn view_palette(&self) -> u8 {
        self.view_palette_with(TintStrength::FULL)
    }

    /// [`Self::view_palette`] with the red and gold tints weakened to
    /// `strength`. See the [example](crate::PlayerPowers).
    #[must_use]
    pub fn view_palette_with(&self, strength: TintStrength) -> u8 {
        let powers = self.inventory.powers();
        let berserk_fade = if powers.berserk() {
            BERSERK_FADE_START
                .saturating_sub(powers.berserk_tics() >> BERSERK_FADE_SHIFT)
        } else {
            0
        };
        let red = weakened(
            u16::from(self.damage_count).max(berserk_fade),
            strength.damage,
        );
        let gold = weakened(u16::from(self.bonus_count), strength.pickup);
        let suit = powers.radiation_suit_tics();
        if red > 0 {
            FIRST_RED_PALETTE + palette_step(red, RED_PALETTES)
        } else if gold > 0 {
            FIRST_BONUS_PALETTE + palette_step(gold, BONUS_PALETTES)
        } else if power_showing(suit) {
            RADIATION_PALETTE
        } else {
            0
        }
    }
}

/// Whether a power's palette or colormap shows: always until its last 128
/// tics, then for 8 tics in 16.
const fn power_showing(tics: u16) -> bool {
    tics > POWER_WARNING_TICS || tics & POWER_BLINK_TICS != 0
}

/// A tint's `count` at `strength`, rounded up so that a weak tint still shows.
fn weakened(count: u16, strength: f64) -> u16 {
    (f64::from(count) * strength.clamp(0.0, 1.0)).ceil() as u16
}

/// One palette per eight counts, rounded up, below `palettes`.
fn palette_step(count: u16, palettes: u8) -> u8 {
    u8::try_from(count.div_ceil(8)).unwrap_or(u8::MAX).min(palettes - 1)
}
