//! Animated sector light levels started by sector specials.
//!
//! Durations and rates are defined in seconds and light units per second
//! and converted to fixed steps at the mover rate, like door timing.
//! Classic values come from id Software's released Doom source
//! (`p_lights.c`, GPL-2.0); only the facts are used.

use serde::{Deserialize, Serialize};

use crate::clock::SimulationRate;
use crate::level::{RuntimeLevel, RuntimeSectorId};
use crate::specials::{LightAction, LightEffect, SectorSpecial};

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

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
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
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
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
#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct SectorLights {
    lights: Vec<SectorLight>,
}

impl SectorLights {
    /// Starts the effect of every sector whose special defines one.
    pub(crate) fn new(level: &mut RuntimeLevel, rate: SimulationRate) -> Self {
        let lit: Vec<_> = level
            .sectors()
            .enumerate()
            .filter_map(|(index, sector)| {
                let effect = sector.special.light?;
                Some((level.sector_id(index)?, effect, sector.light_level))
            })
            .collect();
        let lights = lit
            .into_iter()
            .map(|(id, effect, max_light)| {
                SectorLight::start(level, id, effect, max_light, rate)
            })
            .collect();
        Self { lights }
    }

    /// The sector of every effect.
    pub(crate) fn sectors(&self) -> impl Iterator<Item = RuntimeSectorId> + '_ {
        self.lights.iter().map(|light| light.sector)
    }

    /// The sectors whose light flickers, strobes or burns like fire, with
    /// the brighter light of their effect. A glow changes slowly and is left
    /// out.
    pub(crate) fn steady(
        &self,
    ) -> impl Iterator<Item = (RuntimeSectorId, i32)> + '_ {
        self.lights
            .iter()
            .filter(|light| !matches!(light.behavior, Behavior::Glow { .. }))
            .map(|light| (light.sector, light.max_light))
    }

    pub(crate) fn start_slow_strobe(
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
        self.lights.push(SectorLight::start(
            level,
            sector,
            LightEffect::StrobeSlow,
            max_light,
            rate,
        ));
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
        for light in &mut self.lights {
            let Some(current) =
                level.sector(light.sector).map(|sector| sector.light_level)
            else {
                continue;
            };
            if matches!(light.behavior, Behavior::Glow { .. }) {
                light.glow(level, current, rate);
            } else {
                light.blink(level, current, rate);
            }
        }
    }
}

impl SectorLight {
    /// Starts `effect` in `sector`, whose light is `max_light`.
    fn start(
        level: &mut RuntimeLevel,
        sector: RuntimeSectorId,
        effect: LightEffect,
        max_light: i32,
        rate: SimulationRate,
    ) -> Self {
        let darkest = darkest_neighbour(level, sector, max_light);
        let (behavior, min_light, remaining_steps) = match effect {
            LightEffect::Flicker => (
                Behavior::Flicker,
                darkest,
                tic_steps(rate, random_tics(level, FLICKER_BRIGHT_MASK)),
            ),
            LightEffect::StrobeFast => strobe(
                FAST_STROBE_DARK_TICS,
                random_tics(level, STROBE_START_MASK),
                darkest,
                max_light,
                rate,
            ),
            LightEffect::StrobeSlow => strobe(
                SLOW_STROBE_DARK_TICS,
                random_tics(level, STROBE_START_MASK),
                darkest,
                max_light,
                rate,
            ),
            LightEffect::SyncStrobeFast => {
                strobe(FAST_STROBE_DARK_TICS, 1, darkest, max_light, rate)
            }
            LightEffect::SyncStrobeSlow => {
                strobe(SLOW_STROBE_DARK_TICS, 1, darkest, max_light, rate)
            }
            LightEffect::Glow => (
                Behavior::Glow { rising: false, level: f64::from(max_light) },
                darkest,
                0,
            ),
            LightEffect::FireFlicker => (
                Behavior::Fire,
                darkest.saturating_add(FIRE_STEP),
                tic_steps(rate, FIRE_INTERVAL_TICS),
            ),
        };
        Self { sector, behavior, max_light, min_light, remaining_steps }
    }

    /// Ramps a glow one step from the sector's `current` light.
    fn glow(
        &mut self,
        level: &mut RuntimeLevel,
        current: i32,
        rate: SimulationRate,
    ) {
        let Behavior::Glow { rising, level: value } = &mut self.behavior else {
            return;
        };
        if value.round() as i32 != current {
            *value = f64::from(current);
        }
        let change = GLOW_PER_SECOND * rate.step_seconds();
        let (low, high) =
            (f64::from(self.min_light), f64::from(self.max_light));
        // QUIRK: a step that would pass a bound is not taken; the ramp turns
        // around instead, as in `T_Glow`.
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
        set_light(level, self.sector, value.round() as i32);
    }

    /// Counts down a flicker, strobe or fire and, when the count runs out,
    /// changes the light from `current` and draws the next count.
    fn blink(
        &mut self,
        level: &mut RuntimeLevel,
        current: i32,
        rate: SimulationRate,
    ) {
        self.remaining_steps = self.remaining_steps.saturating_sub(1);
        if self.remaining_steps > 0 {
            return;
        }
        let (next, next_steps) = match self.behavior {
            Behavior::Flicker if current == self.max_light => (
                self.min_light,
                tic_steps(rate, random_tics(level, FLICKER_DARK_MASK)),
            ),
            Behavior::Flicker => (
                self.max_light,
                tic_steps(rate, random_tics(level, FLICKER_BRIGHT_MASK)),
            ),
            Behavior::Strobe { bright_steps, .. }
                if current == self.min_light =>
            {
                (self.max_light, bright_steps)
            }
            Behavior::Strobe { dark_steps, .. } => (self.min_light, dark_steps),
            Behavior::Fire => {
                let amount =
                    i32::from(level.random_mut().byte() & 3) * FIRE_STEP;
                // QUIRK: the floor test uses the current light and the result
                // the full light, as in `T_FireFlicker`.
                let next = if current - amount < self.min_light {
                    self.min_light
                } else {
                    self.max_light - amount
                };
                (next, tic_steps(rate, FIRE_INTERVAL_TICS))
            }
            Behavior::Glow { .. } => return,
        };
        set_light(level, self.sector, next);
        self.remaining_steps = next_steps;
    }
}

impl SectorLights {
    /// Changes the light of the sectors a line's tag selects. A sector that
    /// `is_busy` does not start strobing. Source: `EV_LightTurnOn`,
    /// `EV_TurnTagLightsOff`, `EV_StartLightStrobing`.
    pub(crate) fn apply(
        &mut self,
        level: &mut RuntimeLevel,
        line: usize,
        action: LightAction,
        rate: SimulationRate,
        is_busy: impl Fn(RuntimeSectorId) -> bool,
    ) {
        let Some(tag) = level.line(line).map(|line| line.tag) else {
            return;
        };
        let targets: Vec<_> = level.sectors_with_tag(tag).collect();
        let shared = level.profile().first_brightest_light_goes_to_all();
        let mut brightest = 0;
        for id in targets {
            let Some(sector) = level.sector(id) else { continue };
            let current = sector.light_level;
            let value = match action {
                LightAction::Set(value) => i32::from(value),
                LightAction::BrightestNeighbour => {
                    // QUIRK: the first positive result is reused for the
                    // remaining tagged sectors, as in `EV_LightTurnOn`. Not in
                    // Boom.
                    if brightest == 0 || !shared {
                        brightest =
                            neighbour_lights(level, id).fold(0, i32::max);
                    }
                    brightest
                }
                LightAction::DarkestNeighbour => {
                    darkest_neighbour(level, id, current)
                }
                LightAction::StartSlowStrobe => {
                    if !is_busy(id) {
                        self.start_slow_strobe(level, id, rate);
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
    rate: SimulationRate,
) -> (Behavior, i32, u32) {
    (
        Behavior::Strobe {
            dark_steps: tic_steps(rate, dark_tics),
            bright_steps: tic_steps(rate, STROBE_BRIGHT_TICS),
        },
        if darkest == max_light { 0 } else { darkest },
        tic_steps(rate, start_tics),
    )
}

/// `tics` classic tics as whole fixed steps, at least one.
fn tic_steps(rate: SimulationRate, tics: u32) -> u32 {
    rate.steps_for(f64::from(tics) * TIC).max(1)
}

/// Lowest light among the neighbours of `sector`, or
/// `light` when none is darker.
fn darkest_neighbour(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
    light: i32,
) -> i32 {
    neighbour_lights(level, sector).fold(light, i32::min)
}

/// Lights every sector tagged `tag` between the darkest and the brightest
/// light around it: `amount` is 0 for the first and 1 for the second. Source:
/// MBF's `EV_LightTurnOnPartway`.
pub(crate) fn light_partway(level: &mut RuntimeLevel, tag: i32, amount: f64) {
    let amount = amount.clamp(0.0, 1.0);
    let tagged: Vec<_> = level.tagged_sectors(tag).collect();
    for id in tagged {
        let Some(sector) = level.sector(id) else { continue };
        // QUIRK: the light the sector has now counts as one around it, so a
        // sector darker than its neighbors keeps its own as the darkest.
        let darkest = darkest_neighbour(level, id, sector.light_level);
        let brightest = neighbour_lights(level, id).fold(0, i32::max);
        let light =
            f64::from(brightest) * amount + f64::from(darkest) * (1.0 - amount);
        if let Some(sector) = level.sector_mut(id) {
            sector.light_level = light as i32;
        }
    }
}

fn neighbour_lights(
    level: &RuntimeLevel,
    sector: RuntimeSectorId,
) -> impl Iterator<Item = i32> + '_ {
    level.neighbours(sector).map(|neighbour| neighbour.light_level)
}

#[cfg(test)]
mod tests;
