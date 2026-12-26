use redlink_definitions::SoundEffect;

use crate::clock::SimulationRate;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::level::{LineCrossing, MapPoint, RuntimeLevel};
use crate::movers::{PlatformPhase, SectorMovers, UseOutcome, movable_sectors};
use crate::player::{PlayerBody, PlayerCommand};

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

/// A high floor with neighbours below and above, and two independent triggers.
fn fixture() -> RuntimeLevel {
    let boundaries = [
        (point(-64., -64.), point(-64., 64.), Some(0), Some(1), 4),
        (point(64., -64.), point(64., 64.), Some(0), Some(2), 4),
    ];
    let mut level = RuntimeLevel::test_level(
        &[(64., 224.), (0., 224.), (128., 224.)],
        &boundaries,
        point(0., 0.),
    );
    level.set_test_sector_tag(0, 5);
    for line in 0..2 {
        level.set_test_line_tag(line, 5);
    }
    level
}

fn cross(movers: &mut SectorMovers, level: &mut RuntimeLevel, line: usize) {
    movers.cross_line(level, LineCrossing { line, from_front: true });
}

fn floor(level: &RuntimeLevel) -> f64 {
    level.sectors().next().unwrap().floor_height
}

#[test]
fn walk_once_lift_carries_the_player_down_waits_then_returns() {
    let mut level = fixture();
    level.set_test_line_special(0, 10);
    let mut player = PlayerBody::spawn(&level).unwrap();
    let rate = SimulationRate::new(35.).unwrap();
    let mut movers = SectorMovers::new(&mut level, rate);
    cross(&mut movers, &mut level, 0);
    assert!(!level.line(0).unwrap().special.is_special());
    movers.tic(&mut level, Some(&mut player));
    assert_eq!(floor(&level), 60.);
    assert_eq!(player.feet_z(), 60.);
    for _ in 0..120 {
        movers.tic(&mut level, Some(&mut player));
    }
    assert_eq!(floor(&level), 0.);
    assert_eq!(player.feet_z(), 0.);
    for _ in 0..30 {
        movers.tic(&mut level, Some(&mut player));
    }
    assert_eq!(floor(&level), 64.);
    assert_eq!(player.feet_z(), 64.);
    assert_eq!(movers.active_count(), 0);
    let sounds: Vec<_> = level
        .take_sound_events()
        .map(|event| (event.effect, event.position))
        .collect();
    assert_eq!(
        sounds,
        [
            (SoundEffect::PlatformStart, Some(point(0., 0.))),
            (SoundEffect::PlatformStop, Some(point(0., 0.))),
            (SoundEffect::PlatformStart, Some(point(0., 0.))),
            (SoundEffect::PlatformStop, Some(point(0., 0.))),
        ]
    );
}

#[test]
fn stopped_platform_retains_ownership_then_resumes_for_its_tag() {
    let mut level = fixture();
    level.set_test_line_special(0, 87);
    level.set_test_line_special(1, 54);
    let rate = SimulationRate::new(35.).unwrap();
    let mut movers = SectorMovers::new(&mut level, rate);
    cross(&mut movers, &mut level, 0);
    movers.tic(&mut level, None);
    let before = floor(&level);
    assert_ne!(before, 64.);
    cross(&mut movers, &mut level, 1);
    assert!(!level.line(1).unwrap().special.is_special());
    for _ in 0..8 {
        movers.tic(&mut level, None);
    }
    assert_eq!(floor(&level), before);
    assert_eq!(movers.active_count(), 1);
    cross(&mut movers, &mut level, 0);
    movers.tic(&mut level, None);
    assert_ne!(floor(&level), before);
    assert_eq!(movers.active_count(), 1);
}

#[test]
fn resumed_platform_finishes_the_wait_it_was_in() {
    use crate::movers::PlatformPhase;
    let mut level = fixture();
    let sector = level.sector_id(0).unwrap();
    level.set_test_line_special(0, 87);
    level.set_test_line_special(1, 89);
    let rate = SimulationRate::new(35.).unwrap();
    let mut movers = SectorMovers::new(&mut level, rate);
    cross(&mut movers, &mut level, 0);
    for _ in 0..68 {
        movers.tic(&mut level, None);
    }
    let waiting = movers.platform_phase(sector);
    assert!(matches!(waiting, Some(PlatformPhase::Waiting { .. })));
    let before = floor(&level);
    cross(&mut movers, &mut level, 1);
    assert_eq!(movers.platform_phase(sector), Some(PlatformPhase::InStasis));
    cross(&mut movers, &mut level, 0);
    assert_eq!(movers.platform_phase(sector), waiting);
    for _ in 0..110 {
        movers.tic(&mut level, None);
    }
    assert_ne!(floor(&level), before);
}

#[test]
fn next_floor_platform_copies_the_front_flat_and_clears_the_special_at_start() {
    use crate::movers::changing_floor_surfaces;
    use crate::specials::SectorSpecial;
    use redlink_resources::LumpName;
    let boundaries = [
        (point(-64., -64.), point(-64., 64.), Some(1), Some(0), 4),
        (point(64., -64.), point(64., 64.), Some(0), Some(2), 4),
    ];
    let mut level = RuntimeLevel::test_level(
        &[(64., 224.), (0., 224.), (128., 224.)],
        &boundaries,
        point(0., 0.),
    );
    let target = level.sector_id(0).unwrap();
    let model = level.sector_id(1).unwrap();
    let flat = LumpName::parse("MODEL").unwrap();
    level.sector_mut(target).unwrap().special.raw = 9;
    level.sector_mut(model).unwrap().floor_flat = Some(flat);
    level.set_test_sector_tag(0, 5);
    level.set_test_line_tag(0, 5);
    level.set_test_line_special(0, 22);
    assert_eq!(changing_floor_surfaces(&level), [0].into());
    let rate = SimulationRate::new(35.).unwrap();
    let mut movers = SectorMovers::new(&mut level, rate);
    cross(&mut movers, &mut level, 0);
    let sector = level.sector(target).unwrap();
    assert_eq!(sector.floor_flat, Some(flat));
    assert_eq!(sector.special, SectorSpecial::NONE);
    assert_eq!(sector.floor_height, 64.);
    movers.tic(&mut level, None);
    assert_eq!(floor(&level), 64.5);
    for _ in 0..128 {
        movers.tic(&mut level, None);
    }
    assert_eq!(floor(&level), 128.);
    assert_eq!(movers.active_count(), 0);
}

#[test]
fn a_rising_lift_carries_the_player_with_the_eye_above_its_floor() {
    for (special, dead) in [(10, false), (10, true), (121, false), (121, true)]
    {
        let mut level = fixture();
        level.set_test_line_special(0, special);
        let mut player = PlayerBody::spawn(&level).unwrap();
        if dead {
            player.apply_damage(200);
        }
        let mut world = crate::World::new(level, player);
        let (level, movers, _) = world.parts_mut();
        cross(movers, level, 0);
        let mut planes = Vec::new();
        for frame in 0..600 {
            world.advance(PlayerCommand::default(), false, 1. / 70.);
            let (level, movers) = (world.level(), world.movers());
            movers.interpolated_plane_heights(level, &mut planes);
            let eye = world.view_pose(1.0).1 - f64::from(planes[0]);
            assert!(eye >= 1., "{special} {dead} {frame}: {eye}");
        }
        assert_eq!(floor(world.level()), 64.);
        assert_eq!(world.body().feet_z(), 64.);
    }
}

#[test]
fn perpetual_platforms_start_up_or_down_by_the_levels_random_numbers() {
    let starts_up = |draws: u32| {
        let mut level = fixture();
        level.set_test_line_special(0, 87);
        let rate = SimulationRate::new(35.).unwrap();
        let mut movers = SectorMovers::new(&mut level, rate);
        for _ in 0..draws {
            level.random_mut().byte();
        }
        cross(&mut movers, &mut level, 0);
        let sector = level.tagged_sectors(level.line(0).unwrap().tag).next();
        movers.platform_phase(sector.unwrap()) == Some(PlatformPhase::Up)
    };
    let ups = (0..64).filter(|&draws| starts_up(draws)).count();
    assert!((16..48).contains(&ups), "{ups}");
    assert_eq!(starts_up(5), starts_up(5));
}

/// A rider's drawn eye must stay at its height above the drawn floor in
/// every frame, whatever the frame rate or load: the view and the floor are
/// drawn on one clock.
#[test]
fn a_lift_rider_sees_its_floor_steady_at_any_frame_rate_and_load() {
    for (name, frames) in crate::world::tests::frame_patterns() {
        let mut level = fixture();
        level.set_test_line_special(0, 10);
        let player = PlayerBody::spawn(&level).unwrap();
        let mut world = crate::World::new(level, player);
        let (level, movers, _) = world.parts_mut();
        cross(movers, level, 0);
        let mut planes = Vec::new();
        for (frame, &elapsed) in frames.iter().enumerate() {
            world.advance(PlayerCommand::default(), false, elapsed);
            let (level, movers) = (world.level(), world.movers());
            movers.interpolated_plane_heights(level, &mut planes);
            let eye = world.view_pose(1.0).1 - f64::from(planes[0]);
            assert!((eye - 41.).abs() < 1e-3, "{name} frame {frame}: {eye}");
        }
    }
}

#[test]
fn a_lift_rider_stays_steady_through_descent_wait_and_return() {
    let mut level = fixture();
    level.set_test_line_special(0, 10);
    let player = PlayerBody::spawn(&level).unwrap();
    let mut world = crate::World::new(level, player);
    {
        let (level, movers, _) = world.parts_mut();
        cross(movers, level, 0);
    }
    let mut planes = Vec::new();
    let mut previous = floor(world.level());
    let mut bottom = false;
    for frame in 0..320 {
        world.advance(PlayerCommand::default(), false, 1. / 70.);
        let (level, movers) = (world.level(), world.movers());
        movers.interpolated_plane_heights(level, &mut planes);
        let height = f64::from(planes[0]);
        let eye = world.view_pose(1.0).1 - height;
        assert!((eye - 41.).abs() < 1e-3, "frame {frame}: {eye}");
        let movement = height - previous;
        if bottom {
            assert!(
                (0.0..=2.0).contains(&movement),
                "frame {frame}: {movement}"
            );
        } else {
            assert!(
                (-2.0..=0.0).contains(&movement),
                "frame {frame}: {movement}"
            );
            bottom = height == 0.0;
        }
        previous = height;
    }
    assert!(bottom);
    assert_eq!(previous, 64.);
}

const LIFT: i32 = 0x3400;
const WALK_MANY: i32 = 1;
const PUSH_MANY: i32 = 7;
const PERPETUAL: i32 = 3 << 8;

/// A floor at 64 under Boom rules, between one at 8 and one at 40 whose
/// ceiling is at 48, and a line that runs the generalized lift `special`.
fn boom_lift(special: i32) -> (RuntimeLevel, SectorMovers) {
    let boundaries = [
        (point(-64., -64.), point(-64., 64.), Some(1), Some(0), 4),
        (point(64., -64.), point(64., 64.), Some(0), Some(2), 4),
    ];
    let mut level = RuntimeLevel::test_level(
        &[(64., 224.), (8., 224.), (40., 48.)],
        &boundaries,
        point(0., 0.),
    );
    level.set_test_profile(CompatibilityProfile::new(
        GameFamily::Doom,
        CompatLevel::Boom,
    ));
    level.set_test_sector_tag(0, 5);
    level.set_test_line_tag(0, 5);
    level.set_test_line_special(0, LIFT | special);
    let rate = SimulationRate::new(35.).unwrap();
    let movers = SectorMovers::new(&mut level, rate);
    (level, movers)
}

/// Tics until the floor is at `height`.
fn tics_to(
    level: &mut RuntimeLevel,
    movers: &mut SectorMovers,
    height: f64,
) -> u32 {
    for tics in 0..1_000 {
        if floor(level) == height {
            return tics;
        }
        movers.tic(level, None);
    }
    panic!("the floor stayed at {}", floor(level));
}

#[test]
fn boom_lifts_go_down_to_every_target_and_return() {
    for (target, low) in [(0, 8.), (1, 40.), (2, 48.)] {
        let special = WALK_MANY | target << 8;
        let (mut level, mut movers) = boom_lift(special);
        assert!(movable_sectors(&level).contains(&0));
        cross(&mut movers, &mut level, 0);
        tics_to(&mut level, &mut movers, low);
        movers.tic(&mut level, None);
        assert_eq!(floor(&level), low, "target {target}");
        tics_to(&mut level, &mut movers, 64.);
        movers.tic(&mut level, None);
        assert_eq!(movers.active_count(), 0);
    }
}

#[test]
fn boom_lifts_have_four_speeds_and_four_waits() {
    for (speed, travel) in [2., 4., 8., 16.].into_iter().enumerate() {
        let (mut level, mut movers) =
            boom_lift(WALK_MANY | (speed as i32) << 3);
        cross(&mut movers, &mut level, 0);
        movers.tic(&mut level, None);
        assert_eq!(floor(&level), 64. - travel);
    }
    for (wait, seconds) in [1, 3, 5, 10].into_iter().enumerate() {
        let (mut level, mut movers) = boom_lift(WALK_MANY | (wait as i32) << 6);
        cross(&mut movers, &mut level, 0);
        tics_to(&mut level, &mut movers, 8.);
        // One tic to notice the arrival, and one for the first step up.
        assert_eq!(tics_to(&mut level, &mut movers, 10.), seconds * 35 + 2);
    }
}

#[test]
fn a_perpetual_boom_lift_goes_on_between_the_floors_around_and_can_be_stopped()
{
    let (mut level, mut movers) = boom_lift(WALK_MANY | PERPETUAL);
    level.set_test_line_tag(1, 5);
    level.set_test_line_special(1, 89);
    cross(&mut movers, &mut level, 0);
    for _ in 0..2 {
        tics_to(&mut level, &mut movers, 8.);
        // The neighbors are lower, so its own floor is the highest.
        tics_to(&mut level, &mut movers, 64.);
    }
    assert_eq!(movers.active_count(), 1);
    tics_to(&mut level, &mut movers, 32.);
    cross(&mut movers, &mut level, 1);
    movers.tic(&mut level, None);
    assert_eq!(floor(&level), 32.);
    cross(&mut movers, &mut level, 0);
    movers.tic(&mut level, None);
    assert_ne!(floor(&level), 32.);
}

#[test]
fn a_pushed_boom_lift_is_the_sector_behind_the_line() {
    let (mut level, mut movers) = boom_lift(PUSH_MANY);
    level.set_test_line_tag(0, 0);
    assert_eq!(movable_sectors(&level), [0].into());
    // Sector 0 is behind the line.
    let mut player = PlayerBody::spawn(&level).unwrap();
    movers.use_line_from_front(&mut level, 0, &mut player);
    tics_to(&mut level, &mut movers, 8.);
}

/// The fixture under Boom rules, with toggle 212 on its first line.
fn toggle() -> (RuntimeLevel, SectorMovers) {
    let mut level = fixture();
    level.set_test_profile(CompatibilityProfile::new(
        GameFamily::Doom,
        CompatLevel::Boom,
    ));
    level.set_test_line_special(0, 212);
    let movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    (level, movers)
}

#[test]
fn a_toggle_puts_the_floor_at_the_ceiling_and_back_in_silence() {
    let (mut level, mut movers) = toggle();
    assert!(movable_sectors(&level).contains(&0));
    for height in [224., 64., 224.] {
        cross(&mut movers, &mut level, 0);
        // It stays there until the next toggle.
        for _ in 0..3 {
            movers.tic(&mut level, None);
            assert_eq!(floor(&level), height);
        }
    }
    assert_eq!(level.take_sound_events().count(), 0);
}

#[test]
fn a_toggle_leaves_the_floor_down_under_a_body_and_still_counts() {
    let (mut level, mut movers) = toggle();
    let mut player = PlayerBody::spawn(&level).unwrap();
    cross(&mut movers, &mut level, 0);
    movers.tic(&mut level, Some(&mut player));
    assert_eq!((floor(&level), player.feet_z()), (64., 64.));
    // The next one goes down, where the floor is, and the third up again.
    for height in [64., 224.] {
        cross(&mut movers, &mut level, 0);
        movers.tic(&mut level, None);
        assert_eq!(floor(&level), height);
    }
}

#[test]
fn a_perpetual_lift_line_toggles_a_floor_with_its_tag() {
    const PERPETUAL: i32 = 87;
    let (mut level, mut movers) = toggle();
    level.set_test_line_special(1, PERPETUAL);
    cross(&mut movers, &mut level, 0);
    movers.tic(&mut level, None);
    cross(&mut movers, &mut level, 1);
    movers.tic(&mut level, None);
    assert_eq!(floor(&level), 64.);
}

#[test]
fn a_toggle_switch_is_pressed_even_without_a_sector() {
    let (mut level, mut movers) = toggle();
    level.set_test_line_special(0, 211);
    level.set_test_line_tag(0, 77);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let outcome = movers.use_line_from_front(&mut level, 0, &mut body);
    assert_eq!(outcome, UseOutcome::PlatformsStarted { line: 0, count: 0 });
}

#[test]
fn a_changing_platform_that_a_body_sends_down_tries_again_in_doom_alone() {
    for (compat, active) in [(CompatLevel::Doom19, 1), (CompatLevel::Boom, 0)] {
        let mut level = fixture();
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            compat,
        ));
        level.set_test_line_special(0, 22);
        let sector = level.sector_id(0).unwrap();
        // Two units more than the player needs.
        level.sector_mut(sector).unwrap().ceiling_height = 64. + 58.;
        let mut player = PlayerBody::spawn(&level).unwrap();
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        cross(&mut movers, &mut level, 0);
        let mut highest = 0_f64;
        for _ in 0..200 {
            movers.tic(&mut level, Some(&mut player));
            highest = highest.max(floor(&level));
        }
        assert_eq!(highest, 66.);
        assert_eq!(movers.active_count(), active);
    }
}
