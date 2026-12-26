use super::*;
use crate::LineCrossing;
use redlink_definitions::LumpName;

#[test]
fn classic_raise_floor_carries_grounded_body_at_each_rate() {
    for hz in [35., 70., 140.] {
        let mut level = corridor(128., p(8., 0.), &[]);
        let sector = door_sector(&level);
        level.sector_mut(sector).unwrap().floor_height = 8.;
        level.set_test_sector_tag(DOOR, 5);
        let line = WEST_DOOR_LINE;
        level.set_test_line_special(line, 58);
        level.set_test_line_tag(line, 5);
        let mut body = PlayerBody::spawn(&level).unwrap();
        let rate = SimulationRate::new(hz).unwrap();
        let mut movers = SectorMovers::new(&mut level, rate);
        assert!(movable_sectors(&level).contains(&DOOR));
        movers.cross_line(&mut level, LineCrossing { line, from_front: true });
        assert!(!level.line(line).unwrap().special.is_special());
        run_steps(&mut movers, &mut level, Some(&mut body), (hz / 35.) as u32);
        assert_eq!(body.feet_z(), 9.);
        run_steps(&mut movers, &mut level, Some(&mut body), hz as u32);
        assert_eq!(level.sector(sector).unwrap().floor_height, 32.);
        assert_eq!(body.feet_z(), 32.);
        assert_eq!(movers.active_count(), 0);
        let sounds: Vec<_> = level.take_sound_events().collect();
        assert!(sounds.iter().any(|event| {
            event.effect == redlink_definitions::SoundEffect::StoneMove
        }));
        assert!(sounds.iter().any(|event| {
            event.effect == redlink_definitions::SoundEffect::PlatformStop
        }));
    }
}

#[test]
fn a_raising_floor_lifts_a_corpse_lying_on_it() {
    let mut level = corridor(128., p(-40., 0.), &[]);
    let sector = door_sector(&level);
    level.sector_mut(sector).unwrap().floor_height = 8.;
    let zombieman = level.add_test_monster(p(8., 0.), 3004);
    assert!(level.set_actor_pose(zombieman, p(8., 0.), 8.));
    level.damage_actor(zombieman, 30, None);
    level.set_test_sector_tag(DOOR, 5);
    let line = WEST_DOOR_LINE;
    level.set_test_line_special(line, 58);
    level.set_test_line_tag(line, 5);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    movers.cross_line(&mut level, LineCrossing { line, from_front: true });
    run_steps(&mut movers, &mut level, None, 70);
    assert_eq!(level.sector(sector).unwrap().floor_height, 32.);
    assert_eq!(level.actor(zombieman).unwrap().feet_z(), 32.);
}

#[test]
fn classic_upward_floor_retries_when_clearance_is_blocked() {
    let mut level = corridor(60., p(8., 0.), &[]);
    let sector = door_sector(&level);
    level.set_test_sector_tag(DOOR, 5);
    let line = WEST_DOOR_LINE;
    level.set_test_line_special(line, 58);
    level.set_test_line_tag(line, 5);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    movers.cross_line(&mut level, LineCrossing { line, from_front: false });
    run_steps(&mut movers, &mut level, Some(&mut body), 20);
    assert_eq!(level.sector(sector).unwrap().floor_height, 4.);
    assert_eq!(body.feet_z(), 4.);
    assert_eq!(movers.active_count(), 1);
    run_steps(&mut movers, &mut level, None, 60);
    assert_eq!(level.sector(sector).unwrap().floor_height, 24.);
    assert_eq!(movers.active_count(), 0);
}

#[test]
fn floor_and_door_share_a_slot_only_in_classic_profiles() {
    for (profile, expected) in
        [(CompatLevel::Doom19, 1), (CompatLevel::Boom, 2)]
    {
        let mut level = corridor(0., p(-40., 0.), &[]);
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            profile,
        ));
        level.set_test_sector_tag(DOOR, 5);
        let line = EAST_DOOR_LINE;
        level.set_test_line_special(line, 58);
        level.set_test_line_tag(line, 5);
        let mut body = PlayerBody::spawn(&level).unwrap();
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        assert!(matches!(
            movers.use_line(&mut level, &mut body),
            UseOutcome::DoorStarted { .. }
        ));
        movers.cross_line(&mut level, LineCrossing { line, from_front: true });
        assert_eq!(movers.active_count(), expected);
        assert!(!level.line(line).unwrap().special.is_special());
    }
}

#[test]
fn classic_floor_destinations_and_speeds_follow_the_tagged_geometry() {
    for (special, adjacent_floor, next, destination) in [
        (5, 80., 33., 96.),
        (19, 16., 31., 16.),
        (36, 16., 28., 24.),
        (38, 16., 31., 0.),
        (119, 80., 33., 80.),
        (130, 80., 36., 80.),
        (92, 80., 33., 56.),
    ] {
        let mut level = corridor(128., p(-40., 0.), &[]);
        let sector = door_sector(&level);
        let adjacent = level.sector_id(ROOM_B).unwrap();
        level.sector_mut(sector).unwrap().floor_height = 32.;
        level.sector_mut(adjacent).unwrap().floor_height = adjacent_floor;
        level.set_test_sector_tag(DOOR, 5);
        let line = WEST_DOOR_LINE;
        level.set_test_line_special(line, special);
        level.set_test_line_tag(line, 5);
        let rate = SimulationRate::new(35.).unwrap();
        let mut movers = SectorMovers::new(&mut level, rate);
        movers.cross_line(&mut level, LineCrossing { line, from_front: true });
        run_steps(&mut movers, &mut level, None, 1);
        assert_eq!(
            level.sector(sector).unwrap().floor_height,
            next,
            "special {special}"
        );
        run_steps(&mut movers, &mut level, None, 150);
        assert_eq!(
            level.sector(sector).unwrap().floor_height,
            destination,
            "special {special}"
        );
        assert_eq!(movers.active_count(), 0);
    }
}

#[test]
fn classic_floor_switch_uses_shared_switch_completion() {
    let mut level = corridor(128., p(-40., 0.), &[]);
    let sector = door_sector(&level);
    level.set_test_sector_tag(DOOR, 5);
    let adjacent = level.sector_id(ROOM_B).unwrap();
    level.sector_mut(adjacent).unwrap().floor_height = 24.;
    let mut body = facing_switch(&mut level, 18, 5);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    assert_eq!(
        movers.use_line(&mut level, &mut body),
        UseOutcome::FloorsStarted { line: WEST_WALL, count: 1 }
    );
    assert!(!level.line(WEST_WALL).unwrap().special.is_special());
    assert!(movers.switch_toggled(WEST_WALL));
    run_steps(&mut movers, &mut level, None, 53);
    assert_eq!(level.sector(sector).unwrap().floor_height, 24.);
}

#[test]
fn classic_raise_by_lower_texture_uses_the_cached_height() {
    for (raw, height, destination) in
        [(30, Some(40), 48.), (96, Some(16), 24.), (30, None, 8.)]
    {
        let mut level = corridor(128., p(-40., 0.), &[]);
        let sector = door_sector(&level);
        let state = level.sector_mut(sector).unwrap();
        state.lower_texture_height = height;
        state.floor_height = 8.;
        level.set_test_sector_tag(DOOR, 5);
        let line = WEST_DOOR_LINE;
        level.set_test_line_special(line, raw);
        level.set_test_line_tag(line, 5);
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        movers.cross_line(&mut level, LineCrossing { line, from_front: true });
        run_steps(&mut movers, &mut level, None, 100);
        assert_eq!(level.sector(sector).unwrap().floor_height, destination);
        assert_eq!(
            level.line(line).unwrap().special.raw,
            if raw == 30 { 0 } else { raw }
        );
    }
}

#[test]
fn floor_transfers_capture_the_model_at_activation() {
    for (special, original, model, applied_immediately) in
        [(37, 32., ROOM_A, false), (59, 0., ROOM_A, true)]
    {
        let mut level = corridor(128., p(-40., 0.), &[]);
        let sector = door_sector(&level);
        let model = level.sector_id(model).unwrap();
        let initial_flat = redlink_resources::LumpName::parse("FLAT1").unwrap();
        let model_flat = redlink_resources::LumpName::parse("FLAT2").unwrap();
        level.sector_mut(sector).unwrap().floor_flat = Some(initial_flat);
        level.sector_mut(sector).unwrap().floor_height = original;
        level.sector_mut(model).unwrap().floor_flat = Some(model_flat);
        level.set_test_sector_light(ROOM_A, 160, 9);
        level.set_test_sector_tag(DOOR, 5);
        let line = WEST_DOOR_LINE;
        level.set_test_line_special(line, special);
        level.set_test_line_tag(line, 5);
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        movers.cross_line(&mut level, LineCrossing { line, from_front: true });
        let expected =
            if applied_immediately { model_flat } else { initial_flat };
        assert_eq!(level.sector(sector).unwrap().floor_flat, Some(expected));
        assert_eq!(
            level.sector(sector).unwrap().special.secret,
            applied_immediately
        );
        level.sector_mut(model).unwrap().floor_flat = None;
        level.set_test_sector_light(ROOM_A, 160, 0);
        run_steps(&mut movers, &mut level, None, 100);
        assert_eq!(level.sector(sector).unwrap().floor_flat, Some(model_flat));
        assert!(level.sector(sector).unwrap().special.secret);
    }
}

#[test]
fn classic_stairs_follow_oriented_matching_floors_and_carry_the_player() {
    let boundaries = [
        (p(64., -64.), p(64., 64.), Some(0), Some(1), 4),
        (p(96., -64.), p(96., 64.), Some(1), Some(2), 4),
        (p(128., -64.), p(128., 64.), Some(3), Some(2), 4),
        (p(160., -64.), p(160., 64.), Some(2), Some(4), 4),
    ];
    let mut level =
        RuntimeLevel::test_level(&[(0., 128.); 5], &boundaries, p(0., 0.));
    level.set_test_sector_tag(0, 5);
    level.set_test_line_tag(0, 5);
    level.set_test_line_special(0, 8);
    let differing = level.sector_id(4).unwrap();
    level.sector_mut(differing).unwrap().floor_flat =
        Some(redlink_resources::LumpName::parse("OTHER").unwrap());
    assert_eq!(movable_sectors(&level), [0, 1, 2].into());
    let mut body = PlayerBody::spawn(&level).unwrap();
    let rate = SimulationRate::new(35.).unwrap();
    let mut movers = SectorMovers::new(&mut level, rate);
    movers.cross_line(&mut level, LineCrossing { line: 0, from_front: true });
    assert_eq!(movers.active_count(), 3);
    assert!(!level.line(0).unwrap().special.is_special());
    run_steps(&mut movers, &mut level, Some(&mut body), 4);
    assert_eq!(body.feet_z(), 1.);
    run_steps(&mut movers, &mut level, Some(&mut body), 100);
    let heights: Vec<_> =
        level.sectors().map(|sector| sector.floor_height).collect();
    assert_eq!(heights, [8., 16., 24., 0., 0.]);
    assert_eq!(body.feet_z(), 8.);
}

/// Five floors at 0 under the rules of `profile`, with `boundaries` between
/// them, where line 0 builds slow stairs from the sectors tagged 5.
fn stairs_under(profile: CompatLevel, boundaries: &[Line]) -> RuntimeLevel {
    let mut level =
        RuntimeLevel::test_level(&[(0., 128.); 5], boundaries, p(0., 0.));
    level
        .set_test_profile(CompatibilityProfile::new(GameFamily::Doom, profile));
    level.set_test_line_tag(0, 5);
    level.set_test_line_special(0, 8);
    level
}

fn floor_heights(level: &RuntimeLevel) -> Vec<f64> {
    level.sectors().map(|sector| sector.floor_height).collect()
}

#[test]
fn only_classic_stairs_count_the_busy_sectors_they_pass_over() {
    let boundaries = [
        (p(64., -64.), p(64., 64.), Some(2), Some(1), 4),
        (p(96., -64.), p(96., 64.), Some(2), Some(3), 4),
    ];
    for (profile, second_step) in
        [(CompatLevel::Doom19, 24.), (CompatLevel::Boom, 16.)]
    {
        let mut level = stairs_under(profile, &boundaries);
        level.set_test_sector_tag(2, 5);
        // A perpetual lift between equal floors keeps sector 1 busy.
        level.set_test_sector_tag(1, 6);
        level.set_test_line_tag(1, 6);
        level.set_test_line_special(1, 87);
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        for line in [1, 0] {
            movers.cross_line(
                &mut level,
                LineCrossing { line, from_front: true },
            );
        }
        run_steps(&mut movers, &mut level, None, 100);
        assert_eq!(floor_heights(&level), [0., 0., 8., second_step, 0.]);
    }
}

#[test]
fn classic_stairs_miss_tagged_sectors_before_the_last_step_built() {
    let boundaries = [(p(64., -64.), p(64., 64.), Some(0), Some(4), 4)];
    for (profile, separate) in
        [(CompatLevel::Doom19, 0.), (CompatLevel::Boom, 8.)]
    {
        let mut level = stairs_under(profile, &boundaries);
        level.set_test_sector_tag(0, 5);
        level.set_test_sector_tag(2, 5);
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        movers
            .cross_line(&mut level, LineCrossing { line: 0, from_front: true });
        run_steps(&mut movers, &mut level, None, 100);
        assert_eq!(floor_heights(&level), [8., 0., separate, 0., 16.]);
    }
}

const STAIRS: i32 = 0x3000;
const STAIRS_UP: i32 = 0x100;
const ANY_FLAT: i32 = 0x200;
/// Links from sector 0 to 1 to 2, without the two-sided flag.
const STAIR_LINKS: [Line; 2] = [
    (
        MapPoint { x: 64., y: -64. },
        MapPoint { x: 64., y: 64. },
        Some(0),
        Some(1),
        0,
    ),
    (
        MapPoint { x: 96., y: -64. },
        MapPoint { x: 96., y: 64. },
        Some(1),
        Some(2),
        0,
    ),
];

/// Boom's stairs `special` on line 0, from sector 0 to 2.
fn boom_stairs(special: i32) -> (RuntimeLevel, SectorMovers) {
    let mut level = stairs_under(CompatLevel::Boom, &STAIR_LINKS);
    level.set_test_sector_tag(0, 5);
    level.set_test_line_special(0, STAIRS | special);
    let movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    (level, movers)
}

fn walk_first_line(level: &mut RuntimeLevel, movers: &mut SectorMovers) {
    movers.cross_line(level, LineCrossing { line: 0, from_front: true });
}

#[test]
fn boom_stairs_have_four_steps_four_speeds_and_two_directions() {
    for (field, step) in [4., 8., 16., 24.].into_iter().enumerate() {
        for (up, sign) in [(STAIRS_UP, 1.), (0, -1.)] {
            let special = WALK_MANY | (field as i32) << 6 | up;
            let (mut level, mut movers) = boom_stairs(special);
            assert_eq!(movable_sectors(&level), [0, 1, 2].into());
            walk_first_line(&mut level, &mut movers);
            run_steps(&mut movers, &mut level, None, 400);
            let step = step * sign;
            assert_eq!(
                floor_heights(&level),
                [step, 2. * step, 3. * step, 0., 0.]
            );
        }
    }
    for (field, travel) in [0.25, 0.5, 2., 4.].into_iter().enumerate() {
        let (mut level, mut movers) =
            boom_stairs(WALK_MANY | (field as i32) << 3 | STAIRS_UP);
        walk_first_line(&mut level, &mut movers);
        run_steps(&mut movers, &mut level, None, 1);
        assert_eq!(floor_heights(&level)[0], travel);
    }
}

#[test]
fn only_stairs_that_ignore_flats_go_on_into_another_flat() {
    for (any_flat, steps) in [(0, 1), (ANY_FLAT, 3)] {
        let (mut level, mut movers) = boom_stairs(WALK_MANY | any_flat);
        let other = level.sector_id(1).unwrap();
        level.sector_mut(other).unwrap().floor_flat =
            Some(LumpName::parse("OTHER").unwrap());
        assert_eq!(movable_sectors(&level).len(), steps);
        walk_first_line(&mut level, &mut movers);
        assert_eq!(movers.active_count(), steps);
    }
}

#[test]
fn boom_stairs_wait_for_the_whole_chain_and_then_go_the_other_way() {
    const TURBO: i32 = 3 << 3;
    let (mut level, mut movers) = boom_stairs(WALK_MANY | STAIRS_UP | TURBO);
    walk_first_line(&mut level, &mut movers);
    // Only the first step is done.
    run_steps(&mut movers, &mut level, None, 2);
    assert_eq!(movers.active_count(), 2);
    walk_first_line(&mut level, &mut movers);
    assert_eq!(movers.active_count(), 2);
    run_steps(&mut movers, &mut level, None, 4);
    assert_eq!(floor_heights(&level), [4., 8., 12., 0., 0.]);
    walk_first_line(&mut level, &mut movers);
    run_steps(&mut movers, &mut level, None, 6);
    // Every step counts from where the first one stood.
    assert_eq!(floor_heights(&level), [0., -4., -8., 0., 0.]);
}

#[test]
fn pushed_boom_stairs_start_behind_the_line_and_keep_their_direction() {
    let (mut level, mut movers) = boom_stairs(PUSH_MANY | STAIRS_UP);
    let mut body = PlayerBody::spawn(&level).unwrap();
    assert_eq!(movable_sectors(&level), [1, 2].into());
    for run in [1., 2.] {
        movers.use_line_from_front(&mut level, 0, &mut body);
        run_steps(&mut movers, &mut level, None, 100);
        // The second run starts from where the first step now is.
        assert_eq!(floor_heights(&level)[..3], [0., 4. * run, 4. * run + 4.]);
    }
}

#[test]
fn classic_donut_changes_both_heights_and_transfers_the_ring_flat_on_arrival() {
    use redlink_resources::LumpName;
    let boundaries = [
        (p(64., -64.), p(64., 64.), Some(0), Some(1), 4),
        (p(128., -64.), p(128., 64.), Some(1), Some(2), 4),
    ];
    let mut level = RuntimeLevel::test_level(
        &[(64., 128.), (0., 128.), (32., 128.)],
        &boundaries,
        p(0., 0.),
    );
    let ring = level.sector_id(1).unwrap();
    let model = level.sector_id(2).unwrap();
    let flat = LumpName::parse("MODEL").unwrap();
    level.sector_mut(ring).unwrap().special.raw = 9;
    level.sector_mut(model).unwrap().floor_flat = Some(flat);
    level.set_test_sector_tag(0, 5);
    level.set_test_line_tag(0, 5);
    level.set_test_line_special(0, 9);
    assert_eq!(movable_sectors(&level), [0, 1].into());
    assert_eq!(changing_floor_surfaces(&level), [1].into());
    let rate = SimulationRate::new(35.).unwrap();
    let mut movers = SectorMovers::new(&mut level, rate);
    let mut body = PlayerBody::spawn(&level).unwrap();
    assert_eq!(
        movers.activate_use(&mut level, 0, true, &mut body),
        UseOutcome::FloorsStarted { line: 0, count: 2 },
    );
    assert!(!level.line(0).unwrap().special.is_special());
    run_steps(&mut movers, &mut level, None, 1);
    let heights: Vec<_> =
        level.sectors().map(|sector| sector.floor_height).collect();
    assert_eq!(heights, [63.5, 0.5, 32.]);
    assert_ne!(level.sector(ring).unwrap().floor_flat, Some(flat));
    run_steps(&mut movers, &mut level, None, 64);
    let heights: Vec<_> =
        level.sectors().map(|sector| sector.floor_height).collect();
    assert_eq!(heights, [32.; 3]);
    assert_eq!(level.sector(ring).unwrap().floor_flat, Some(flat));
    assert_eq!(level.sector(ring).unwrap().special, SectorSpecial::NONE);
}

/// The corridor with the middle part's floor at `floor`, moved by `special`
/// on the west wall.
fn middle_floor(floor: f64, special: i32) -> (RuntimeLevel, SectorMovers) {
    let mut level = corridor(128., p(-100., 0.), &[]);
    let middle = door_sector(&level);
    level.sector_mut(middle).unwrap().floor_height = floor;
    level.set_test_sector_tag(DOOR, 9);
    level.set_test_line_tag(WEST_WALL, 9);
    level.set_test_line_special(WEST_WALL, special);
    let movers =
        SectorMovers::new(&mut level, SimulationRate::new(35.).unwrap());
    (level, movers)
}

fn cross_west_wall(movers: &mut SectorMovers, level: &mut RuntimeLevel) {
    let crossing = LineCrossing { line: WEST_WALL, from_front: true };
    movers.cross_line(level, crossing);
}

#[test]
fn a_floor_carries_monsters_and_corpses_that_only_reach_into_it() {
    let feet = |level: &RuntimeLevel, id| level.actor(id).unwrap().feet_z();
    let (mut level, mut movers) = middle_floor(0., 92);
    let edge = level.add_test_monster(p(-10., 0.), 3004);
    let corpse = level.add_test_monster(p(26., 0.), 3004);
    let clear = level.add_test_monster(p(-60., 0.), 3004);
    level.damage_actor(corpse, 1000, None);
    run_steps(&mut movers, &mut level, None, 40);
    cross_west_wall(&mut movers, &mut level);
    run_steps(&mut movers, &mut level, None, 30);
    assert_eq!(feet(&level, edge), 24.);
    assert_eq!(feet(&level, corpse), 24.);
    assert_eq!(feet(&level, clear), 0.);

    level.set_test_line_special(WEST_WALL, 82);
    cross_west_wall(&mut movers, &mut level);
    run_steps(&mut movers, &mut level, None, 10);
    assert_eq!(feet(&level, edge), 14.);
    run_steps(&mut movers, &mut level, None, 20);
    assert_eq!(feet(&level, edge), 0.);
    assert_eq!(feet(&level, corpse), 0.);
}

#[test]
fn a_monster_at_the_edge_of_a_rising_lift_sends_it_back_down() {
    let (mut level, mut movers) = middle_floor(60., 88);
    let middle = door_sector(&level);
    level.sector_mut(middle).unwrap().ceiling_height = 100.;
    let floor =
        |level: &RuntimeLevel| level.sector(middle).unwrap().floor_height;
    cross_west_wall(&mut movers, &mut level);
    run_steps(&mut movers, &mut level, None, 20);
    assert_eq!(floor(&level), 0.);
    level.add_test_monster(p(-10., 0.), 3004);
    // Three seconds down, then up until less than the 56 units a zombieman
    // needs are left below the ceiling.
    let mut highest = 0_f64;
    for _ in 0..200 {
        run_steps(&mut movers, &mut level, None, 1);
        highest = highest.max(floor(&level));
    }
    assert_eq!(highest, 44.);
}

#[test]
fn crushing_floors_stop_8_units_below_the_lowest_ceiling_around() {
    let (mut level, mut movers) = middle_floor(0., 94);
    cross_west_wall(&mut movers, &mut level);
    run_steps(&mut movers, &mut level, None, 120);
    // Room B is 96 units high.
    let middle = door_sector(&level);
    assert_eq!(level.sector(middle).unwrap().floor_height, 88.);
    assert_eq!(movers.active_count(), 0);
}

// Boom's generalized floors.

const FLOOR: i32 = 0x6000;
const WALK_MANY: i32 = 1;
const PUSH_MANY: i32 = 7;
const UP: i32 = 0x40;
const NEIGHBOUR_MODEL: i32 = 0x20;
const HIGHEST_FLOOR: i32 = 0;
const LOWEST_FLOOR: i32 = 1 << 7;
const NEXT_FLOOR: i32 = 2 << 7;
const LOWEST_CEILING: i32 = 3 << 7;
const CEILING: i32 = 4 << 7;
const LOWER_TEXTURE: i32 = 5 << 7;
const BY_24: i32 = 6 << 7;
const BY_32: i32 = 7 << 7;
const CLEAR_TYPE: i32 = 1 << 10;
const KEEP_TYPE: i32 = 2 << 10;
const COPY_TYPE: i32 = 3 << 10;
/// Damage 10, as Boom numbers it.
const DAMAGE: i32 = 2 << 5;
const SECRET: i32 = 0x80;

/// The corridor under Boom rules, with floors at 40 in the door sector, 16
/// in room A and 64 in room B, whose ceiling is at 96.
fn stepped_corridor(special: i32) -> (RuntimeLevel, SectorMovers) {
    let mut level = corridor(128., p(-40., 0.), &[]);
    level.set_test_profile(CompatibilityProfile::new(
        GameFamily::Doom,
        CompatLevel::Boom,
    ));
    for (index, floor) in [(DOOR, 40.), (ROOM_A, 16.), (ROOM_B, 64.)] {
        let id = level.sector_id(index).unwrap();
        level.sector_mut(id).unwrap().floor_height = floor;
    }
    let door = level.sector_id(DOOR).unwrap();
    level.sector_mut(door).unwrap().lower_texture_height = Some(8);
    level.set_test_sector_tag(DOOR, 5);
    level.set_test_line_tag(WEST_WALL, 5);
    level.set_test_line_special(WEST_WALL, FLOOR | special);
    let movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    (level, movers)
}

fn walk(level: &mut RuntimeLevel, movers: &mut SectorMovers) {
    let crossing = LineCrossing { line: WEST_WALL, from_front: true };
    movers.cross_line(level, crossing);
}

fn floor(level: &RuntimeLevel) -> f64 {
    level.sectors().nth(DOOR).unwrap().floor_height
}

#[test]
fn floors_reach_every_target_in_both_directions() {
    for (target, up, down) in [
        (HIGHEST_FLOOR, 64., 64.),
        (LOWEST_FLOOR, 16., 16.),
        (NEXT_FLOOR, 64., 16.),
        (LOWEST_CEILING, 96., 96.),
        (CEILING, 128., 128.),
        (LOWER_TEXTURE, 48., 32.),
        (BY_24, 64., 16.),
        (BY_32, 72., 8.),
    ] {
        for (direction, destination) in [(UP, up), (0, down)] {
            let special = WALK_MANY | target | direction;
            let (mut level, mut movers) = stepped_corridor(special);
            assert!(movable_sectors(&level).contains(&DOOR));
            walk(&mut level, &mut movers);
            run_steps(&mut movers, &mut level, None, 100);
            assert_eq!(floor(&level), destination, "{special:#x}");
            assert_eq!(movers.active_count(), 0);
        }
    }
}

#[test]
fn a_numbered_boom_line_lowers_the_floor_to_the_next() {
    let (mut level, mut movers) = stepped_corridor(0);
    let room_b = level.sector_id(ROOM_B).unwrap();
    level.sector_mut(room_b).unwrap().floor_height = 30.;
    level.set_test_line_special(WEST_WALL, 220);
    for destination in [30., 16.] {
        walk(&mut level, &mut movers);
        run_steps(&mut movers, &mut level, None, 30);
        assert_eq!(floor(&level), destination);
    }
}

#[test]
fn a_target_the_wrong_way_is_reached_at_once() {
    let (mut level, mut movers) = stepped_corridor(WALK_MANY | HIGHEST_FLOOR);
    walk(&mut level, &mut movers);
    run_steps(&mut movers, &mut level, None, 1);
    assert_eq!(floor(&level), 64.);
}

#[test]
fn each_speed_doubles_the_one_before() {
    for (speed, travel) in [(0, 1.), (1, 2.), (2, 4.), (3, 8.)] {
        let special = WALK_MANY | BY_32 | UP | (speed << 3);
        let (mut level, mut movers) = stepped_corridor(special);
        walk(&mut level, &mut movers);
        run_steps(&mut movers, &mut level, None, 1);
        assert_eq!(floor(&level), 40. + travel);
    }
}

#[test]
fn a_push_line_moves_the_sector_behind_it() {
    let (mut level, mut movers) = stepped_corridor(0);
    level.set_test_line_special(WEST_WALL, 0);
    level.set_test_line_special(WEST_DOOR_LINE, FLOOR | PUSH_MANY | BY_24);
    assert_eq!(movable_sectors(&level), [DOOR].into());
    let mut body = PlayerBody::spawn(&level).unwrap();
    let outcome =
        movers.use_line_from_front(&mut level, WEST_DOOR_LINE, &mut body);
    assert_eq!(
        outcome,
        UseOutcome::FloorsStarted { line: WEST_DOOR_LINE, count: 1 }
    );
    run_steps(&mut movers, &mut level, None, 60);
    assert_eq!(floor(&level), 16.);
}

#[test]
fn a_change_takes_its_surface_from_the_line_or_the_neighbour_at_the_end() {
    let [old, room_a, room_b] =
        ["OLD", "FLATA", "FLATB"].map(|name| LumpName::parse(name).ok());
    // Down to room A's height; the walked line fronts on room B.
    for (change, flat, special) in [
        (COPY_TYPE, room_b, SECRET),
        (KEEP_TYPE, room_b, DAMAGE),
        (CLEAR_TYPE, room_b, 0),
        (COPY_TYPE | NEIGHBOUR_MODEL, room_a, 0),
        (KEEP_TYPE | NEIGHBOUR_MODEL, room_a, DAMAGE),
        // Nothing around is at 8, so nothing changes.
        (COPY_TYPE | NEIGHBOUR_MODEL | BY_32, old, DAMAGE),
    ] {
        // BY_32 holds every bit of the target field.
        let target = if change & BY_32 == 0 { LOWEST_FLOOR } else { 0 };
        let (mut level, mut movers) =
            stepped_corridor(WALK_MANY | target | change);
        for (index, flat, special) in
            [(DOOR, old, DAMAGE), (ROOM_A, room_a, 0), (ROOM_B, room_b, SECRET)]
        {
            level.set_test_sector_light(index, 0, special);
            let id = level.sector_id(index).unwrap();
            level.sector_mut(id).unwrap().floor_flat = flat;
        }
        const ROOM_B_LINE: usize = 9;
        level.set_test_line_special(
            ROOM_B_LINE,
            FLOOR | WALK_MANY | target | change,
        );
        level.set_test_line_tag(ROOM_B_LINE, 5);
        assert_eq!(changing_floor_surfaces(&level), [DOOR].into());
        movers.cross_line(
            &mut level,
            LineCrossing { line: ROOM_B_LINE, from_front: true },
        );
        let door = level.sectors().next().unwrap();
        assert_eq!(door.floor_flat, old, "the change waits for the end");
        run_steps(&mut movers, &mut level, None, 100);
        let door = level.sectors().next().unwrap();
        assert_eq!((door.floor_flat, door.special.raw), (flat, special));
    }
}

#[test]
fn change_only_lines_copy_the_line_or_a_level_neighbour_at_once() {
    let [old, room_a, room_b] =
        ["OLD", "FLATA", "FLATB"].map(|name| LumpName::parse(name).ok());
    const LIKE_LINE: i32 = 153;
    const LIKE_NEIGHBOUR: i32 = 239;
    // The line fronts on room A at 16, and room B is at 64.
    for (number, height, flat, special) in [
        (LIKE_LINE, 40., room_a, SECRET),
        (LIKE_NEIGHBOUR, 64., room_b, 0),
        (LIKE_NEIGHBOUR, 40., old, DAMAGE),
    ] {
        let (mut level, mut movers) = stepped_corridor(0);
        for (index, flat, special) in
            [(DOOR, old, DAMAGE), (ROOM_A, room_a, SECRET), (ROOM_B, room_b, 0)]
        {
            level.set_test_sector_light(index, 0, special);
            let id = level.sector_id(index).unwrap();
            level.sector_mut(id).unwrap().floor_flat = flat;
        }
        let door = level.sector_id(DOOR).unwrap();
        level.sector_mut(door).unwrap().floor_height = height;
        level.set_test_line_special(WEST_WALL, number);
        assert_eq!(changing_floor_surfaces(&level), [DOOR].into());
        walk(&mut level, &mut movers);
        let sector = level.sector(door).unwrap();
        assert_eq!((sector.floor_flat, sector.special.raw), (flat, special));
        assert_eq!(sector.floor_height, height);
        // A tagged sector uses the line up, even one that stays as it is.
        assert!(!level.line(WEST_WALL).unwrap().special.is_special());
    }
}

#[test]
fn a_boom_floor_stops_at_its_ceiling_and_a_classic_one_does_not() {
    const RAISE_BY_24: i32 = 92;
    for (rules, destination) in
        [(CompatLevel::Boom, 50.), (CompatLevel::Doom19, 64.)]
    {
        let (mut level, mut movers) = stepped_corridor(0);
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            rules,
        ));
        level.set_test_line_special(WEST_WALL, RAISE_BY_24);
        let door = level.sector_id(DOOR).unwrap();
        level.sector_mut(door).unwrap().ceiling_height = 50.;
        walk(&mut level, &mut movers);
        run_steps(&mut movers, &mut level, None, 60);
        assert_eq!(floor(&level), destination);
        assert_eq!(movers.active_count(), 0);
    }
}

#[test]
fn a_crushing_boom_floor_holds_at_the_body_it_damages() {
    const CRUSH: i32 = 0x1000;
    let (mut level, mut movers) =
        stepped_corridor(WALK_MANY | CRUSH | CEILING | UP);
    let room_b = level.sector_id(ROOM_B).unwrap();
    let room_b = level.sector_mut(room_b).unwrap();
    (room_b.floor_height, room_b.ceiling_height) = (16., 128.);
    let id = level.add_test_monster(p(8., 0.), 3004);
    level.set_actor_pose(id, p(8., 0.), 40.);
    walk(&mut level, &mut movers);
    // The zombieman, 56 tall, fits up to 72 and is dead two hits later.
    run_steps(&mut movers, &mut level, None, 36);
    assert_eq!(floor(&level), 72.);
    assert!(level.actor(id).unwrap().health() < 20);
    run_steps(&mut movers, &mut level, None, 100);
    assert!(!level.actor(id).unwrap().is_alive());
    assert_eq!(floor(&level), 128.);
}

#[test]
fn a_line_with_the_sector_on_both_sides_makes_it_a_neighbor_in_doom_alone() {
    let boundaries = [
        (p(64., -64.), p(64., 64.), Some(0), Some(0), 4),
        (p(96., -64.), p(96., 64.), Some(0), Some(1), 4),
    ];
    for (compat, count) in [(CompatLevel::Doom19, 2), (CompatLevel::Boom, 1)] {
        let level = stairs_under(compat, &boundaries);
        let sector = level.sector_id(0).unwrap();
        assert_eq!(level.neighbours(sector).count(), count);
    }
}

#[test]
fn fast_stairs_crush_in_boom_alone() {
    let boundaries = [(p(64., -64.), p(64., 64.), Some(0), Some(1), 4)];
    for (compat, special, hurts) in [
        (CompatLevel::Doom19, 100, false),
        (CompatLevel::Boom, 100, true),
        (CompatLevel::Boom, 8, false),
    ] {
        let mut level = stairs_under(compat, &boundaries);
        level.set_test_line_special(0, special);
        level.set_test_sector_tag(0, 5);
        let sector = level.sector_id(0).unwrap();
        level.sector_mut(sector).unwrap().ceiling_height = 60.;
        let mut body = PlayerBody::spawn(&level).unwrap();
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        walk_first_line(&mut level, &mut movers);
        run_steps(&mut movers, &mut level, Some(&mut body), 100);
        assert_eq!(body.inventory().health() < 100, hurts, "{special}");
    }
}
