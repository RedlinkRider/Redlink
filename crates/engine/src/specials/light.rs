//! Animated sector light levels started by sector specials.
//!
//! Durations and rates are defined in seconds and light units per second
//! and converted to fixed steps at the mover rate, like door timing.
//! Classic values come from id Software's released Doom source
//! (`p_lights.c`, GPL-2.0); only the facts are used.

use super::clock::SimulationRate;
use super::{LightAction, LightEffect, SectorMovers, SectorSpecial};
use crate::level::{RuntimeLevel, RuntimeSectorId};

const TIC: f64 = 1.0 / 35.0;
/// Bright and dark times of a random flicker are drawn from these masks,
/// in tics.
// QUIRK: masking with 64 yields 0 or 64, so a flicker stays bright for
// either 1 or 65 tics, as in `T_LightFlash`.
const FLICKER_BRIGHT_MASK: u8 = 64;
const FLICKER_DARK_MASK: u8 = 7;
const STROBE_BRIGHT_TICS: u32 = 5;
const FAST_STROBE_DARK_TICS: u32 = 15;
const SLOW_STROBE_DARK_TICS: u32 = 35;
/// An unsynchronized strobe starts after 1 to 8 tics.
const STROBE_START_MASK: u8 = 7;
/// Glow changes 8 light units per tic.
const GLOW_PER_SECOND: f64 = 8.0 * 35.0;
const FIRE_INTERVAL_TICS: u32 = 4;
/// Fire flicker dims by 0, 16, 32 or 48 and stays this far above the
/// darkest neighbour.
const FIRE_STEP: i32 = 16;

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
}

impl SectorLights {
    /// Starts the effect of every sector whose special defines one.
    pub(crate) fn new(level: &mut RuntimeLevel, rate: SimulationRate) -> Self {
        let steps = |tics: u32| rate.steps_for(f64::from(tics) * TIC).max(1);
        let mut lights = Vec::new();
        let lit: Vec<_> = level
            .sectors()
            .enumerate()
            .filter_map(|(index, sector)| {
                let effect = sector.special.light?;
                Some((level.sector_id(index)?, effect, sector.light_level))
            })
            .collect();
        for (id, effect, max_light) in lit {
            let darkest = darkest_neighbour(level, id, max_light);
            let (behavior, min_light, remaining_steps) = match effect {
                LightEffect::Flicker => (
                    Behavior::Flicker,
                    darkest,
                    steps(random_tics(level, FLICKER_BRIGHT_MASK)),
                ),
                LightEffect::StrobeFast => strobe(
                    FAST_STROBE_DARK_TICS,
                    random_tics(level, STROBE_START_MASK),
                    darkest,
                    max_light,
                    steps,
                ),
                LightEffect::StrobeSlow => strobe(
                    SLOW_STROBE_DARK_TICS,
                    random_tics(level, STROBE_START_MASK),
                    darkest,
                    max_light,
                    steps,
                ),
                LightEffect::SyncStrobeFast => {
                    strobe(FAST_STROBE_DARK_TICS, 1, darkest, max_light, steps)
                }
                LightEffect::SyncStrobeSlow => {
                    strobe(SLOW_STROBE_DARK_TICS, 1, darkest, max_light, steps)
                }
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
        Self { lights }
    }

    /// The sectors whose light flickers, strobes or burns like fire, with
    /// the brighter light of their effect. A glow changes slowly and is left
    /// out.
    pub(super) fn steady(
        &self,
    ) -> impl Iterator<Item = (RuntimeSectorId, i32)> + '_ {
        self.lights
            .iter()
            .filter(|light| !matches!(light.behavior, Behavior::Glow { .. }))
            .map(|light| (light.sector, light.max_light))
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
            random_tics(level, STROBE_START_MASK),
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
            let Some(current) =
                level.sector(light.sector).map(|sector| sector.light_level)
            else {
                continue;
            };
            if let Behavior::Glow { rising, level: value } = &mut light.behavior
            {
                if value.round() as i32 != current {
                    *value = f64::from(current);
                }
                let change = GLOW_PER_SECOND * rate.step_seconds();
                let (low, high) =
                    (f64::from(light.min_light), f64::from(light.max_light));
                // QUIRK: a step that would pass a bound is not taken; the
                // ramp turns around instead, as in `T_Glow`.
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
                set_light(level, light.sector, value.round() as i32);
                continue;
            }
            light.remaining_steps = light.remaining_steps.saturating_sub(1);
            if light.remaining_steps > 0 {
                continue;
            }
            let (next, next_steps) = match light.behavior {
                Behavior::Flicker if current == light.max_light => (
                    light.min_light,
                    steps(random_tics(level, FLICKER_DARK_MASK)),
                ),
                Behavior::Flicker => (
                    light.max_light,
                    steps(random_tics(level, FLICKER_BRIGHT_MASK)),
                ),
                Behavior::Strobe { bright_steps, .. }
                    if current == light.min_light =>
                {
                    (light.max_light, bright_steps)
                }
                Behavior::Strobe { dark_steps, .. } => {
                    (light.min_light, dark_steps)
                }
                Behavior::Fire => {
                    let amount =
                        i32::from(level.random_mut().byte() & 3) * FIRE_STEP;
                    // QUIRK: the floor test uses the current light and the
                    // result the full light, as in `T_FireFlicker`.
                    let next = if current - amount < light.min_light {
                        light.min_light
                    } else {
                        light.max_light - amount
                    };
                    (next, steps(FIRE_INTERVAL_TICS))
                }
                Behavior::Glow { .. } => continue,
            };
            set_light(level, light.sector, next);
            light.remaining_steps = next_steps;
        }
    }
}

impl SectorMovers {
    /// Changes the light of the sectors a line's tag selects. Source:
    /// `EV_LightTurnOn`, `EV_TurnTagLightsOff`, `EV_StartLightStrobing`.
    pub(super) fn apply_light(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
        action: LightAction,
    ) {
        let Some(tag) = level.line(line).map(|line| line.tag) else {
            return;
        };
        let targets: Vec<_> = level.tagged_sectors(tag).collect();
        let mut brightest = 0;
        for id in targets {
            let Some(sector) = level.sector(id) else { continue };
            let current = sector.light_level;
            let value = match action {
                LightAction::Set(value) => i32::from(value),
                LightAction::BrightestNeighbour => {
                    // QUIRK: the first positive result is reused for the
                    // remaining tagged sectors, as in `EV_LightTurnOn`.
                    if brightest == 0 {
                        brightest =
                            neighbour_lights(level, id).fold(0, i32::max);
                    }
                    brightest
                }
                LightAction::DarkestNeighbour => {
                    darkest_neighbour(level, id, current)
                }
                LightAction::StartSlowStrobe => {
                    if !self.doors.contains_key(&id)
                        && !self.floors.contains_key(&id)
                    {
                        self.lights.start_slow_strobe(
                            level,
                            id,
                            self.clock.rate(),
                        );
                    }
                    continue;
                }
            };
            set_light(level, id, value);
        }
    }
}

fn set_light(level: &mut RuntimeLevel, sector: RuntimeSectorId, light: i32) {
    if let Some(sector) = level.sector_mut(sector) {
        sector.light_level = light;
    }
}

/// A random number of tics: the bits of `mask`, plus 1.
fn random_tics(level: &mut RuntimeLevel, mask: u8) -> u32 {
    u32::from(level.random_mut().byte() & mask) + 1
}

fn strobe(
    dark_tics: u32,
    start_tics: u32,
    darkest: i32,
    max_light: i32,
    steps: impl Fn(u32) -> u32,
) -> (Behavior, i32, u32) {
    (
        Behavior::Strobe {
            dark_steps: steps(dark_tics),
            bright_steps: steps(STROBE_BRIGHT_TICS),
        },
        if darkest == max_light { 0 } else { darkest },
        steps(start_tics),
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

fn neighbour_lights(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
) -> impl Iterator<Item = i32> + '_ {
    level.neighbours(sector).map(|neighbour| neighbour.light_level)
}

#[cfg(test)]
mod tests;
