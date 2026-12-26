use super::*;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::level::{LineCrossing, MapPoint};
use crate::movers::SectorMovers;
use crate::movers::tests::advance;

const LIT: usize = 0;
const NEIGHBOUR: usize = 1;

fn p(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

/// Sector 0 (light `light`, classic sector type `special`) beside sector 1
/// (light `neighbour`), joined by one two-sided line.
fn level(light: i32, special: i32, neighbour: i32) -> RuntimeLevel {
    let lines = [(p(0., -32.), p(0., 32.), Some(LIT), Some(NEIGHBOUR), 0)];
    let mut level = RuntimeLevel::test_level(
        &[(0., 128.), (0., 128.)],
        &lines,
        p(-16., 0.),
    );
    level.set_test_sector_light(LIT, light, special);
    level.set_test_sector_light(NEIGHBOUR, neighbour, 0);
    level
}

fn light(level: &RuntimeLevel) -> i32 {
    level.sectors().nth(LIT).unwrap().light_level
}

/// Light of the lit sector after each of `tics` classic tics at `hz`.
fn trace(level: &mut RuntimeLevel, hz: f64, tics: u32) -> Vec<i32> {
    let rate = SimulationRate::new(hz).unwrap();
    let mut movers = SectorMovers::new(level, rate);
    let steps_per_tic = (hz / 35.0).round() as u32;
    (0..tics)
        .map(|_| {
            for _ in 0..steps_per_tic {
                movers.tic(level, None);
            }
            light(level)
        })
        .collect()
}

/// Lengths of the runs of equal values, without the unfinished last run.
fn runs(values: &[i32]) -> Vec<(i32, usize)> {
    let mut runs: Vec<(i32, usize)> = Vec::new();
    for &value in values {
        match runs.last_mut() {
            Some((last, count)) if *last == value => *count += 1,
            _ => runs.push((value, 1)),
        }
    }
    runs.pop();
    runs
}

#[test]
fn synchronized_strobes_blink_with_classic_timing_at_any_rate() {
    for hz in [35.0, 70.0, 140.0] {
        // Type 13: fast strobe in sync. Dark 15 tics, bright 5.
        let fast = runs(&trace(&mut level(200, 13, 96), hz, 80));
        assert_eq!(fast[..4], [(96, 15), (200, 5), (96, 15), (200, 5)]);
        // Type 12: slow strobe in sync. Dark 35 tics, bright 5.
        let slow = runs(&trace(&mut level(200, 12, 96), hz, 120));
        assert_eq!(slow[..3], [(96, 35), (200, 5), (96, 35)]);
    }
}

#[test]
fn a_strobe_without_a_darker_neighbour_blinks_to_black() {
    let values = trace(&mut level(160, 13, 160), 70.0, 40);
    assert_eq!(runs(&values)[..2], [(0, 15), (160, 5)]);
}

#[test]
fn unsynchronized_strobes_start_within_eight_tics() {
    // Type 2: fast strobe, random start.
    let values = trace(&mut level(200, 2, 96), 70.0, 60);
    let first_dark = values.iter().position(|&value| value == 96).unwrap();
    assert!(first_dark < 8, "{values:?}");
    let blink = runs(&values[first_dark..]);
    assert_eq!(blink[..2], [(96, 15), (200, 5)]);
}

#[test]
fn glow_ramps_eight_units_a_tic_between_the_two_lights() {
    // At the classic rate the trace is the original's: down from 160 while
    // the next step stays above 96, then up while it stays below 160.
    let values = trace(&mut level(160, 8, 96), 35.0, 40);
    let expected: Vec<i32> = (1..=7)
        .map(|tic| 160 - tic * 8)
        .chain([104])
        .chain((1..=6).map(|tic| 104 + tic * 8))
        .chain([152, 144])
        .collect();
    assert_eq!(values[..expected.len()], expected);

    // A finer rate keeps the speed and the bounds, with finer turns.
    let fine = trace(&mut level(160, 8, 96), 70.0, 40);
    assert_eq!(fine[..7], expected[..7]);
    assert!(fine.iter().all(|value| (97..160).contains(value)));
    assert!(fine.contains(&100) && fine.contains(&156));
}

#[test]
fn random_flicker_alternates_between_the_two_lights_with_classic_times() {
    let values = trace(&mut level(192, 1, 64), 70.0, 2000);
    let runs = runs(&values);
    assert!(runs.len() > 20);
    for (value, tics) in runs.iter().skip(1) {
        match value {
            // Bright for 1 or 65 tics; dark for 1 to 8.
            192 => assert!([1, 65].contains(tics), "{tics}"),
            64 => assert!((1..=8).contains(tics), "{tics}"),
            other => panic!("unexpected light {other}"),
        }
    }
    assert!(runs.contains(&(192, 65)));
}

#[test]
fn fire_flicker_dims_in_steps_of_16_every_four_tics() {
    let values = trace(&mut level(160, 17, 64), 70.0, 800);
    // Full light less 0, 16, 32 or 48, or the floor of the darkest
    // neighbour plus 16 when the current light less the amount is lower.
    let allowed = [160, 144, 128, 112, 80];
    assert!(values.iter().all(|value| allowed.contains(value)));
    for dimmed in allowed {
        assert!(values.contains(&dimmed), "{dimmed} never appeared");
    }
    for (_, tics) in runs(&values[3..]) {
        assert_eq!(tics % 4, 0);
    }
}

#[test]
fn sectors_without_a_light_special_keep_their_light() {
    let mut level = level(160, 9, 64);
    assert!(trace(&mut level, 70.0, 200).iter().all(|&value| value == 160));
}

#[test]
fn steady_lights_stay_bright_while_the_effect_keeps_running() {
    // Flicker, fast strobe, slow strobe and fire flicker.
    for special in [1, 2, 3, 17] {
        let mut level = level(160, special, 96);
        let mut movers =
            SectorMovers::new(&mut level, SimulationRate::default());
        let mut darkest = i32::MAX;
        for _ in 0..200 {
            let steady: Vec<_> = movers.steady_lights().collect();
            assert_eq!(steady, [(level.sector_id(0).unwrap(), 160)]);
            movers.tic(&mut level, None);
            darkest = darkest.min(light(&level));
        }
        assert!(darkest < 160, "{special}");
    }
    // A glow is slow enough to leave alone, and so is a plain sector.
    for special in [8, 0] {
        let mut level = level(160, special, 96);
        let movers = SectorMovers::new(&mut level, SimulationRate::default());
        assert_eq!(movers.steady_lights().count(), 0);
    }
}

#[test]
fn light_effects_do_not_depend_on_frame_partition() {
    let rate = SimulationRate::DEFAULT;
    let mut whole = level(192, 1, 64);
    let mut split = level(192, 1, 64);
    let mut whole_movers = SectorMovers::new(&mut whole, rate);
    let mut split_movers = SectorMovers::new(&mut split, rate);
    for _ in 0..40 {
        advance(&mut whole_movers, &mut whole, None, 0.2);
        for part in [0.013, 0.087, 0.04, 0.06] {
            advance(&mut split_movers, &mut split, None, part);
        }
        assert_eq!(light(&whole), light(&split));
    }
}

#[test]
fn classic_walk_lights_use_their_decoded_brightness_rules() {
    for (special, expected, remaining) in [
        (12, 96, 0),
        (13, 255, 0),
        (35, 35, 0),
        (79, 35, 79),
        (80, 96, 80),
        (81, 255, 81),
        (104, 96, 0),
    ] {
        let mut level = level(160, 0, 96);
        level.set_test_sector_tag(LIT, 5);
        level.set_test_line_tag(0, 5);
        level.set_test_line_special(0, special);
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        movers.cross_line(
            &mut level,
            crate::LineCrossing { line: 0, from_front: false },
        );
        assert_eq!(light(&level), expected, "special {special}");
        assert_eq!(level.line(0).unwrap().special.raw, remaining);
    }
}

#[test]
fn walk_strobe_starts_a_slow_effect_and_clears_the_sector_special() {
    let mut level = level(160, 9, 96);
    level.set_test_sector_tag(LIT, 5);
    level.set_test_line_tag(0, 5);
    level.set_test_line_special(0, 17);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    movers.cross_line(
        &mut level,
        crate::LineCrossing { line: 0, from_front: true },
    );
    assert_eq!(level.sectors().next().unwrap().special, SectorSpecial::NONE);
    let values: Vec<_> = (0..60)
        .map(|_| {
            movers.tic(&mut level, None);
            light(&level)
        })
        .skip_while(|&value| value == 160)
        .collect();
    assert_eq!(runs(&values)[..2], [(96, 35), (160, 5)]);
}

#[test]
fn lights_draw_from_the_levels_random_numbers_and_repeat_in_a_new_game() {
    const FLICKER: i32 = 1;
    let mut first = level(200, FLICKER, 100);
    let expected = trace(&mut first, 35.0, 500);
    first.start_new_game(first.skill());
    // A new game restores the sectors from before the fixture lit them.
    first.set_test_sector_light(LIT, 200, FLICKER);
    first.set_test_sector_light(NEIGHBOUR, 100, 0);
    assert_eq!(trace(&mut first, 35.0, 500), expected);

    let mut later = level(200, FLICKER, 100);
    later.random_mut().byte();
    assert_ne!(trace(&mut later, 35.0, 500), expected);
}

#[test]
fn a_light_line_without_a_tag_lights_the_sectors_without_one() {
    for rules in [CompatLevel::Doom19, CompatLevel::Boom] {
        let mut level = level(160, 0, 96);
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            rules,
        ));
        level.set_test_sector_tag(NEIGHBOUR, 5);
        level.set_test_line_special(0, 13);
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        let crossing = LineCrossing { line: 0, from_front: true };
        movers.cross_line(&mut level, crossing);
        let lights: Vec<_> =
            level.sectors().map(|sector| sector.light_level).collect();
        assert_eq!(lights, [255, 96], "{rules:?}");
    }
}

#[test]
fn each_sector_gets_the_brightest_light_around_itself_in_boom_alone() {
    let line = |x, back| (p(x, -32.), p(x, 32.), Some(0), Some(back), 0);
    let lines = [line(0., 2), (p(9., 0.), p(9., 9.), Some(1), Some(3), 0)];
    for (compat, second) in [(CompatLevel::Doom19, 96), (CompatLevel::Boom, 64)]
    {
        let mut level =
            RuntimeLevel::test_level(&[(0., 128.); 4], &lines, p(-16., 0.));
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            compat,
        ));
        for (sector, light) in [(0, 0), (1, 0), (2, 96), (3, 64)] {
            level.set_test_sector_light(sector, light, 0);
        }
        level.set_test_sector_tag(0, 5);
        level.set_test_sector_tag(1, 5);
        level.set_test_line_tag(0, 5);
        level.set_test_line_special(0, 80);
        SectorMovers::new(&mut level, SimulationRate::DEFAULT)
            .cross_line(&mut level, LineCrossing { line: 0, from_front: true });
        let lights: Vec<_> =
            level.sectors().map(|sector| sector.light_level).collect();
        assert_eq!(lights, [96, second, 96, 64]);
    }
}
