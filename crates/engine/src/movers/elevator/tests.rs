use redlink_definitions::SoundEffect;

use crate::clock::SimulationRate;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::level::{LineCrossing, MapPoint, RuntimeLevel};
use crate::movers::{SectorMovers, movable_sectors};
use crate::player::PlayerBody;

const UP: i32 = 228;
const DOWN: i32 = 232;
const CALL: i32 = 236;

/// A cabin with its floor at 64 and room for `height`, between neighbors with
/// floors at 0 and 128. The first line fronts on the lower one.
fn shaft(special: i32, height: f64) -> (RuntimeLevel, SectorMovers) {
    let point = |x, y| MapPoint { x, y };
    let lines = [
        (point(-64., -64.), point(-64., 64.), Some(1), Some(0), 4),
        (point(64., -64.), point(64., 64.), Some(0), Some(2), 4),
    ];
    let bounds = [(64., 64. + height), (0., 256.), (128., 256.)];
    let mut level = RuntimeLevel::test_level(&bounds, &lines, point(0., 0.));
    level.set_test_profile(CompatibilityProfile::new(
        GameFamily::Doom,
        CompatLevel::Boom,
    ));
    level.set_test_sector_tag(0, 5);
    level.set_test_line_tag(0, 5);
    level.set_test_line_special(0, special);
    let movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    (level, movers)
}

fn call(level: &mut RuntimeLevel, movers: &mut SectorMovers) {
    movers.cross_line(level, LineCrossing { line: 0, from_front: true });
}

fn planes(level: &RuntimeLevel) -> (f64, f64) {
    let cabin = level.sectors().next().unwrap();
    (cabin.floor_height, cabin.ceiling_height)
}

#[test]
fn an_elevator_moves_both_planes_at_4_units_a_tic_to_each_target() {
    for (special, step, floor) in
        [(UP, 4., 128.), (DOWN, -4., 0.), (CALL, -4., 0.)]
    {
        let (mut level, mut movers) = shaft(special, 96.);
        assert_eq!(movable_sectors(&level), [0].into());
        call(&mut level, &mut movers);
        movers.tic(&mut level, None);
        assert_eq!(planes(&level), (64. + step, 160. + step), "{special}");
        // Another call finds both planes busy.
        call(&mut level, &mut movers);
        assert_eq!(movers.active_count(), 1);
        for _ in 0..16 {
            movers.tic(&mut level, None);
        }
        assert_eq!(planes(&level), (floor, floor + 96.), "{special}");
        assert_eq!(movers.active_count(), 0);
    }
}

#[test]
fn an_elevator_travels_as_fast_at_every_simulation_rate() {
    for (rate, tics) in [(35., 8), (70., 16), (140., 32)] {
        let (mut level, _) = shaft(UP, 96.);
        let rate = SimulationRate::new(rate).unwrap();
        let mut movers = SectorMovers::new(&mut level, rate);
        call(&mut level, &mut movers);
        for _ in 0..tics {
            movers.tic(&mut level, None);
        }
        let (floor, ceiling) = planes(&level);
        assert!((floor - 96.).abs() < 1e-9 && (ceiling - 192.).abs() < 1e-9);
    }
}

#[test]
fn an_elevator_carries_the_player_both_ways() {
    for (special, floor) in [(UP, 128.), (DOWN, 0.)] {
        let (mut level, mut movers) = shaft(special, 96.);
        let mut player = PlayerBody::spawn(&level).unwrap();
        call(&mut level, &mut movers);
        for _ in 0..17 {
            movers.tic(&mut level, Some(&mut player));
            assert_eq!(player.feet_z(), planes(&level).0);
        }
        assert_eq!(player.feet_z(), floor);
    }
}

#[test]
fn a_cabin_barely_as_tall_as_its_rider_stays_put() {
    for (special, step) in [(UP, 4.), (DOWN, -4.)] {
        for (height, moves) in [(59., false), (60., true)] {
            let (mut level, mut movers) = shaft(special, height);
            let mut player = PlayerBody::spawn(&level).unwrap();
            call(&mut level, &mut movers);
            movers.tic(&mut level, Some(&mut player));
            let floor = if moves { 64. + step } else { 64. };
            assert_eq!(planes(&level), (floor, floor + height));
            assert_eq!(movers.active_count(), 1);
        }
    }
}

#[test]
fn an_elevator_without_a_next_floor_arrives_at_once() {
    let (mut level, mut movers) = shaft(UP, 96.);
    let cabin = level.sector_id(0).unwrap();
    level.sector_mut(cabin).unwrap().floor_height = 128.;
    call(&mut level, &mut movers);
    movers.tic(&mut level, None);
    assert_eq!(planes(&level), (128., 160.));
    assert_eq!(movers.active_count(), 0);
    let mut sounds = level.take_sound_events();
    assert!(sounds.any(|s| s.effect == SoundEffect::PlatformStop));
}
