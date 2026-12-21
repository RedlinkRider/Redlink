//! The status bar face, which bloodies with lost health, looks toward the
//! attacker, grins at new weapons and rages while attack is held.

use std::f64::consts::{FRAC_PI_4, PI, TAU};

use redlink_engine::{PlayerBody, WeaponType};

const PAIN_LEVELS: u16 = 5;
const STRAIGHT_TICS: u8 = 17;
const TURN_TICS: u8 = 35;
const EVIL_GRIN_TICS: u8 = 70;
const RAMPAGE_DELAY_TICS: u8 = 70;
/// Health lost in one tic that shows the ouch face. Source: `ST_MUCHPAIN`.
const MUCH_PAIN: u16 = 20;
/// Tics replayed at most when drawing falls behind the world.
const MAX_CATCH_UP_TICS: u32 = 35;

pub(crate) const GOD_PICTURE: &str = "STFGOD0";
pub(crate) const DEAD_PICTURE: &str = "STFDEAD0";

/// A living face's look, drawn at the face's pain level.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Expression {
    /// Looking ahead, glancing to one of three sides.
    Straight(u8),
    TurnRight,
    TurnLeft,
    Ouch,
    EvilGrin,
    Rampage,
}

impl Expression {
    /// Index into [`expression_picture_names`].
    pub(crate) const fn picture_index(self) -> usize {
        match self {
            Self::Straight(glance) => glance as usize,
            Self::TurnRight => 3,
            Self::TurnLeft => 4,
            Self::Ouch => 5,
            Self::EvilGrin => 6,
            Self::Rampage => 7,
        }
    }
}

/// The patches for each expression at one pain level.
pub(crate) fn expression_picture_names(pain_level: u8) -> [String; 8] {
    let level = pain_level;
    [
        format!("STFST{level}0"),
        format!("STFST{level}1"),
        format!("STFST{level}2"),
        format!("STFTR{level}0"),
        format!("STFTL{level}0"),
        format!("STFOUCH{level}"),
        format!("STFEVL{level}"),
        format!("STFKILL{level}"),
    ]
}

pub(crate) const fn pain_level_count() -> u8 {
    PAIN_LEVELS as u8
}

/// The face the status bar shows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Face {
    Expression { expression: Expression, pain_level: u8 },
    God,
    Dead,
}

/// What the face reacts to on one tic.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FaceInput {
    pub(crate) health: u16,
    pub(crate) damage_count: u8,
    /// The attacker's direction from the view, in radians from -π to π,
    /// counterclockwise positive.
    pub(crate) attacker_angle: Option<f64>,
    pub(crate) invulnerable: bool,
    pub(crate) attack_held: bool,
    /// One bit per owned [`WeaponType`], in [`WeaponType::ALL`] order.
    pub(crate) weapons: u16,
}

impl FaceInput {
    pub(crate) fn from_player(player: &PlayerBody) -> Self {
        let inventory = player.inventory();
        let position = player.position();
        let attacker_angle = player.attacker().map(|attacker| {
            let toward =
                (attacker.y - position.y).atan2(attacker.x - position.x);
            let turn = (toward - player.yaw_radians()).rem_euclid(TAU);
            if turn > PI { turn - TAU } else { turn }
        });
        let weapons = WeaponType::ALL
            .into_iter()
            .enumerate()
            .filter(|&(_, weapon)| inventory.owns_weapon(weapon))
            .fold(0, |weapons, (bit, _)| weapons | 1 << bit);
        Self {
            health: inventory.health(),
            damage_count: player.damage_count(),
            attacker_angle,
            invulnerable: inventory.god_mode()
                || inventory.powers().invulnerability_tics() > 0,
            attack_held: player.attack_held(),
            weapons,
        }
    }
}

/// The face's state, stepped once per world tic.
#[derive(Clone, Debug)]
pub(crate) struct StatusFace {
    face: Face,
    /// Which reactions may replace the current one. Source: `st_priority`.
    priority: u8,
    tics_left: u8,
    previous_health: u16,
    previous_weapons: u16,
    rampage_countdown: Option<u8>,
    random: u32,
    last_tic: Option<u32>,
}

impl Default for StatusFace {
    fn default() -> Self {
        Self {
            face: Face::Expression {
                expression: Expression::Straight(0),
                pain_level: 0,
            },
            priority: 0,
            tics_left: 0,
            previous_health: 100,
            previous_weapons: 0,
            rampage_countdown: None,
            random: 1,
            last_tic: None,
        }
    }
}

impl StatusFace {
    pub(crate) const fn face(&self) -> Face {
        self.face
    }

    /// Steps the face to world tic `tic`, starting over when the tic count
    /// goes back, as on a new map.
    pub(crate) fn advance_to(&mut self, tic: u32, input: &FaceInput) {
        let steps = match self.last_tic {
            Some(last) if tic >= last => (tic - last).min(MAX_CATCH_UP_TICS),
            _ => {
                *self = Self {
                    previous_health: input.health,
                    previous_weapons: input.weapons,
                    ..Self::default()
                };
                1
            }
        };
        self.last_tic = Some(tic);
        for _ in 0..steps {
            self.step(input);
        }
    }

    /// Picks the face for one tic, strongest reaction first; a reaction gives
    /// way only to one of higher priority. Source: `ST_updateFaceWidget`.
    fn step(&mut self, input: &FaceInput) {
        let pain_level = pain_level(input.health);
        let expression =
            |expression| Face::Expression { expression, pain_level };
        let much_pain =
            self.previous_health.saturating_sub(input.health) > MUCH_PAIN;
        if input.health == 0 {
            self.show(Face::Dead, 9, 1);
        }
        if self.priority < 9 && input.weapons & !self.previous_weapons != 0 {
            self.show(expression(Expression::EvilGrin), 8, EVIL_GRIN_TICS);
        }
        // Redlink keeps the ouch face for its full time. In the original the
        // next tic of an attacker's hit replaces it with a turned face.
        let ouch_showing = self.priority == 7
            && matches!(
                self.face,
                Face::Expression { expression: Expression::Ouch, .. }
            );
        if self.priority < 8
            && !ouch_showing
            && input.damage_count > 0
            && let Some(angle) = input.attacker_angle
        {
            let looks = if much_pain {
                Expression::Ouch
            } else if angle.abs() < FRAC_PI_4 {
                Expression::Rampage
            } else if angle < 0.0 {
                Expression::TurnRight
            } else {
                Expression::TurnLeft
            };
            self.show(expression(looks), 7, TURN_TICS);
        }
        if self.priority < 7 && input.damage_count > 0 {
            if much_pain {
                self.show(expression(Expression::Ouch), 7, TURN_TICS);
            } else {
                self.show(expression(Expression::Rampage), 6, TURN_TICS);
            }
        }
        if self.priority < 6 {
            self.rampage_countdown = match self.rampage_countdown {
                _ if !input.attack_held => None,
                None => Some(RAMPAGE_DELAY_TICS),
                Some(tics) if tics > 1 => Some(tics - 1),
                Some(_) => {
                    self.show(expression(Expression::Rampage), 5, 1);
                    Some(1)
                }
            };
        }
        if self.priority < 5 && input.invulnerable {
            self.show(Face::God, 4, 1);
        }
        if self.tics_left == 0 {
            let glance = self.next_random() % 3;
            let glance = u8::try_from(glance).unwrap_or(0);
            self.show(
                expression(Expression::Straight(glance)),
                0,
                STRAIGHT_TICS,
            );
        }
        self.tics_left = self.tics_left.saturating_sub(1);
        self.previous_health = input.health;
        self.previous_weapons = input.weapons;
    }

    fn show(&mut self, face: Face, priority: u8, tics: u8) {
        self.face = face;
        self.priority = priority;
        self.tics_left = tics;
    }

    fn next_random(&mut self) -> u32 {
        self.random =
            self.random.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        self.random >> 16
    }
}

/// How bloodied the face is: 0 at 80 health or more, up to 4 near death.
fn pain_level(health: u16) -> u8 {
    let lost = 100 - health.min(100);
    u8::try_from(lost * PAIN_LEVELS / 101).unwrap_or(0)
}

#[cfg(test)]
mod tests;
