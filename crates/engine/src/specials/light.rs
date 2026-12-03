//! Animated sector light levels started by sector specials.
//!
//! Durations and rates are defined in seconds and light units per second
//! and converted to fixed steps at the mover rate, like door timing.
//! Classic values come from id Software's released Doom source
//! (`p_lights.c`, GPL-2.0); only the facts are used.

use super::clock::SimulationRate;
use super::{LightEffect, SectorSpecial};
use crate::level::{RuntimeLevel, RuntimeSectorId};

const TIC: f64 = 1.0 / 35.0;
/// Bright and dark times of a random flicker are drawn from these masks,
/// in tics. Masking with 64 yields 0 or 64, so a flicker stays bright for
/// either 1 or 65 tics, as in the original.
const FLICKER_BRIGHT_MASK: u32 = 64;
const FLICKER_DARK_MASK: u32 = 7;
const STROBE_BRIGHT_TICS: u32 = 5;
const FAST_STROBE_DARK_TICS: u32 = 15;
const SLOW_STROBE_DARK_TICS: u32 = 35;
/// An unsynchronized strobe starts after 1 to 8 tics.
const STROBE_START_MASK: u32 = 7;
/// Glow changes 8 light units per tic.
const GLOW_PER_SECOND: f64 = 8.0 * 35.0;
const FIRE_INTERVAL_TICS: u32 = 4;
/// Fire flicker dims by 0, 16, 32 or 48 and stays this far above the
/// darkest neighbour.
const FIRE_STEP: i32 = 16;

/// Small deterministic generator for light timing. It is private to one
/// level's lights, so light flicker never perturbs other simulation.
#[derive(Clone, Copy, Debug)]
struct LightRandom(u32);

impl LightRandom {
    /// Returns a value in `0..=255`.
    fn next(&mut self) -> u32 {
        // xorshift32; the state is never zero.
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) & 0xFF
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Behavior {
    /// Random flicker between the sector's light and its darkest
    /// neighbour's.
    Flicker,
    /// Regular blink with fixed dark and bright durations, in steps.
    Strobe { dark_steps: u32, bright_steps: u32 },
    /// Continuous ramp between the two lights; `rising` is the direction.
    Glow { rising: bool, level: f64 },
    /// Random dimming every few tics.
    Fire,
}

/// One sector's active light effect.
#[derive(Clone, Copy, Debug, PartialEq)]
struct SectorLight {
    sector: RuntimeSectorId,
    behavior: Behavior,
    /// Light the sector had at level start.
    max_light: i32,
    min_light: i32,
    /// Steps until the next change; unused by glow.
    remaining_steps: u32,
}

/// Light effects of one level.
#[derive(Clone, Debug)]
pub(crate) struct SectorLights {
    lights: Vec<SectorLight>,
    random: LightRandom,
}

impl SectorLights {
    /// Starts the effect of every sector whose special defines one.
    pub(crate) fn new(level: &RuntimeLevel, rate: SimulationRate) -> Self {
        let mut random = LightRandom(0x9E37_79B9);
        let steps = |tics: u32| rate.steps_for(f64::from(tics) * TIC).max(1);
        let mut lights = Vec::new();
        for (index, sector) in level.sectors().enumerate() {
            let Some(effect) = sector.special.light else { continue };
            let Some(id) = level.sector_id(index) else { continue };
            let max_light = sector.light_level;
            let darkest = darkest_neighbour(level, id, max_light);
            let (behavior, min_light, remaining_steps) = match effect {
                LightEffect::Flicker => (
                    Behavior::Flicker,
                    darkest,
                    steps((random.next() & FLICKER_BRIGHT_MASK) + 1),
                ),
                LightEffect::StrobeFast => strobe(
                    FAST_STROBE_DARK_TICS,
                    &mut random,
                    false,
                    darkest,
                    max_light,
                    steps,
                ),
                LightEffect::StrobeSlow => strobe(
                    SLOW_STROBE_DARK_TICS,
                    &mut random,
                    false,
                    darkest,
                    max_light,
                    steps,
                ),
                LightEffect::SyncStrobeFast => strobe(
                    FAST_STROBE_DARK_TICS,
                    &mut random,
                    true,
                    darkest,
                    max_light,
                    steps,
                ),
                LightEffect::SyncStrobeSlow => strobe(
                    SLOW_STROBE_DARK_TICS,
                    &mut random,
                    true,
                    darkest,
                    max_light,
                    steps,
                ),
                LightEffect::Glow => (
                    Behavior::Glow {
                        rising: false,
                        level: f64::from(max_light),
                    },
                    darkest,
                    0,
                ),
                LightEffect::FireFlicker => (
                    Behavior::Fire,
                    darkest.saturating_add(FIRE_STEP),
                    steps(FIRE_INTERVAL_TICS),
                ),
            };
            lights.push(SectorLight {
                sector: id,
                behavior,
                max_light,
                min_light,
                remaining_steps,
            });
        }
        Self { lights, random }
    }

    pub(super) fn start_slow_strobe(
        &mut self,
        level: &mut RuntimeLevel,
        sector: RuntimeSectorId,
        rate: SimulationRate,
    ) {
        let Some(max_light) =
            level.sector(sector).map(|sector| sector.light_level)
        else {
            return;
        };
        let darkest = darkest_neighbour(level, sector, max_light);
        let steps = |tics: u32| rate.steps_for(f64::from(tics) * TIC).max(1);
        let (behavior, min_light, remaining_steps) = strobe(
            SLOW_STROBE_DARK_TICS,
            &mut self.random,
            false,
            darkest,
            max_light,
            steps,
        );
        self.lights.push(SectorLight {
            sector,
            behavior,
            max_light,
            min_light,
            remaining_steps,
        });
        if let Some(sector) = level.sector_mut(sector) {
            sector.special = SectorSpecial::NONE;
        }
    }

    /// Advances every effect by one fixed step.
    pub(crate) fn step(
        &mut self,
        level: &mut RuntimeLevel,
        rate: SimulationRate,
    ) {
        let steps = |tics: u32| rate.steps_for(f64::from(tics) * TIC).max(1);
        for light in &mut self.lights {
            let Some(sector) = level.sector_mut(light.sector) else {
                continue;
            };
            if let Behavior::Glow { rising, level: value } = &mut light.behavior
            {
                if value.round() as i32 != sector.light_level {
                    *value = f64::from(sector.light_level);
                }
                let change = GLOW_PER_SECOND * rate.step_seconds();
                let (low, high) =
                    (f64::from(light.min_light), f64::from(light.max_light));
                // Like the original, a step that would pass a bound is not
                // taken; the ramp turns around instead.
                if *rising {
                    if *value + change >= high {
                        *rising = false;
                    } else {
                        *value += change;
                    }
                } else if *value - change <= low {
                    *rising = true;
                } else {
                    *value -= change;
                }
                sector.light_level = value.round() as i32;
                continue;
            }
            light.remaining_steps = light.remaining_steps.saturating_sub(1);
            if light.remaining_steps > 0 {
                continue;
            }
            match light.behavior {
                Behavior::Flicker => {
                    if sector.light_level == light.max_light {
                        sector.light_level = light.min_light;
                        light.remaining_steps =
                            steps((self.random.next() & FLICKER_DARK_MASK) + 1);
                    } else {
                        sector.light_level = light.max_light;
                        light.remaining_steps = steps(
                            (self.random.next() & FLICKER_BRIGHT_MASK) + 1,
                        );
                    }
                }
                Behavior::Strobe { dark_steps, bright_steps } => {
                    if sector.light_level == light.min_light {
                        sector.light_level = light.max_light;
                        light.remaining_steps = bright_steps;
                    } else {
                        sector.light_level = light.min_light;
                        light.remaining_steps = dark_steps;
                    }
                }
                Behavior::Fire => {
                    let amount = (self.random.next() & 3) as i32 * FIRE_STEP;
                    // The floor test uses the current light and the result
                    // the full light, as in the original.
                    sector.light_level =
                        if sector.light_level - amount < light.min_light {
                            light.min_light
                        } else {
                            light.max_light - amount
                        };
                    light.remaining_steps = steps(FIRE_INTERVAL_TICS);
                }
                Behavior::Glow { .. } => {}
            }
        }
    }
}

fn strobe(
    dark_tics: u32,
    random: &mut LightRandom,
    in_sync: bool,
    darkest: i32,
    max_light: i32,
    steps: impl Fn(u32) -> u32,
) -> (Behavior, i32, u32) {
    let start =
        if in_sync { 1 } else { (random.next() & STROBE_START_MASK) + 1 };
    (
        Behavior::Strobe {
            dark_steps: steps(dark_tics),
            bright_steps: steps(STROBE_BRIGHT_TICS),
        },
        if darkest == max_light { 0 } else { darkest },
        steps(start),
    )
}

/// Lowest light among sectors sharing a two-sided line with `sector`, or
/// `light` when none is darker.
fn darkest_neighbour(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
    light: i32,
) -> i32 {
    neighbour_lights(level, sector).fold(light, i32::min)
}

pub(super) fn neighbour_lights(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
) -> impl Iterator<Item = i32> + '_ {
    level
        .lines()
        .filter_map(move |line| match (line.front, line.back) {
            (Some(front), Some(back)) if front == sector => Some(back),
            (Some(front), Some(back)) if back == sector => Some(front),
            _ => None,
        })
        .filter_map(|neighbour| level.sector(neighbour))
        .map(|neighbour| neighbour.light_level)
}

#[cfg(test)]
mod tests;
