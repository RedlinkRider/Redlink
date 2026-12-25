use super::*;
use crate::LineCrossing;
use redlink_definitions::actors::ActorClass;
use redlink_definitions::{LumpName, SoundEffect};

#[test]
fn only_a_boom_line_raises_the_ceiling_and_lowers_the_floor_at_once() {
    let boundaries = [(p(64., -64.), p(64., 64.), Some(0), Some(1), 4)];
    for (profile, special, expected) in [
        (CompatLevel::Doom19, 40, 32.),
        (CompatLevel::Boom, 40, 32.),
        (CompatLevel::Boom, 151, 31.),
    ] {
        let mut level = RuntimeLevel::test_level(
            &[(32., 128.), (0., 160.)],
            &boundaries,
            p(0., 0.),
        );
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            profile,
        ));
        level.set_test_sector_tag(0, 5);
        level.set_test_line_tag(0, 5);
        level.set_test_line_special(0, special);
        let rate = SimulationRate::new(35.).unwrap();
        let mut movers = SectorMovers::new(&mut level, rate);
        movers
            .cross_line(&mut level, LineCrossing { line: 0, from_front: true });
        let left = level.line(0).unwrap().special.is_special();
        assert_eq!(left, special == 151);
        run_steps(&mut movers, &mut level, None, 1);
        let sector = level.sectors().next().unwrap();
        assert_eq!(sector.ceiling_height, 129.);
        assert_eq!(sector.floor_height, expected);
    }
}

#[test]
fn ceiling_raise_counts_a_neighbour_across_a_line_without_the_two_sided_flag() {
    let boundaries = [(p(64., -64.), p(64., 64.), Some(0), Some(1), 0)];
    let mut level = RuntimeLevel::test_level(
        &[(32., 128.), (0., 160.)],
        &boundaries,
        p(0., 0.),
    );
    level.set_test_sector_tag(0, 5);
    level.set_test_line_tag(0, 5);
    level.set_test_line_special(0, 40);
    let rate = SimulationRate::new(35.).unwrap();
    let mut movers = SectorMovers::new(&mut level, rate);
    movers.cross_line(&mut level, LineCrossing { line: 0, from_front: true });
    run_steps(&mut movers, &mut level, None, 1);
    assert_eq!(level.sectors().next().unwrap().ceiling_height, 129.);
}

#[test]
fn classic_clearance_ceiling_slows_when_blocked_and_can_be_stopped_by_tag() {
    let boundaries = [
        (p(64., -64.), p(64., 64.), Some(0), Some(1), 4),
        (p(96., -64.), p(96., 64.), Some(1), None, 0),
    ];
    let mut level = RuntimeLevel::test_level(
        &[(0., 64.), (0., 128.)],
        &boundaries,
        p(0., 0.),
    );
    level.set_test_sector_tag(0, 5);
    for line in 0..2 {
        level.set_test_line_tag(line, 5);
    }
    level.set_test_line_special(0, 44);
    level.set_test_line_special(1, 74);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let rate = SimulationRate::new(35.).unwrap();
    let mut movers = SectorMovers::new(&mut level, rate);
    movers.cross_line(&mut level, LineCrossing { line: 0, from_front: true });
    run_steps(&mut movers, &mut level, Some(&mut body), 9);
    assert_eq!(level.sectors().next().unwrap().ceiling_height, 56.);
    run_steps(&mut movers, &mut level, None, 4);
    assert_eq!(level.sectors().next().unwrap().ceiling_height, 55.5);
    movers.cross_line(&mut level, LineCrossing { line: 1, from_front: true });
    run_steps(&mut movers, &mut level, None, 10);
    assert_eq!(level.sectors().next().unwrap().ceiling_height, 55.5);
    assert_eq!(movers.active_count(), 1);
    assert!(
        !movers.ceiling_slot_available(&level, level.sector_id(0).unwrap())
    );
}

#[test]
fn dynamic_actors_retain_identity_when_damage_kills_them() {
    let mut level = corridor(128., p(-80., 0.), &[]);
    let id = level
        .spawn_actor(RuntimeActorSpawn {
            position: p(-40., 0.),
            feet_z: 0.,
            radius: 8.,
            height: 24.,
            health: 15,
            solid: true,
        })
        .unwrap();
    assert_eq!(level.damage_actor(id, 10, None), Some(10));
    assert_eq!(level.actor(id).map(|actor| actor.health()), Some(5));
    assert_eq!(level.damage_actor(id, 10, None), Some(5));
    let dead = level.actor(id).unwrap();
    assert!(!dead.is_alive());
    assert!(!dead.is_solid());
    assert_eq!(dead.health(), 0);
    assert_eq!(level.damage_actor(id, 10, None), Some(0));
}

#[test]
fn ceiling_crushers_damage_living_players_but_ignore_dead_players() {
    let make_level = || {
        RuntimeLevel::test_level(
            &[(0., 64.)],
            &[(p(100., -64.), p(100., 64.), Some(0), None, 0)],
            p(0., 0.),
        )
    };
    let rate = SimulationRate::new(35.).unwrap();

    let mut level = make_level();
    level.set_test_sector_tag(0, 9);
    level.set_test_line_tag(0, 9);
    level.set_test_line_special(0, 6);
    let mut player = PlayerBody::spawn(&level).unwrap();
    let mut movers = SectorMovers::new(&mut level, rate);
    movers.cross_line(&mut level, LineCrossing { line: 0, from_front: true });
    run_steps(&mut movers, &mut level, Some(&mut player), 12);
    assert_eq!(player.inventory().health(), 80);
    assert_eq!(
        level.sector(level.sector_id(0).unwrap()).unwrap().ceiling_height,
        40.
    );

    let mut dead_level = make_level();
    dead_level.set_test_sector_tag(0, 9);
    dead_level.set_test_line_tag(0, 9);
    dead_level.set_test_line_special(0, 6);
    let mut dead = PlayerBody::spawn(&dead_level).unwrap();
    dead.apply_damage(100);
    let mut dead_movers = SectorMovers::new(&mut dead_level, rate);
    dead_movers.cross_line(
        &mut dead_level,
        LineCrossing { line: 0, from_front: true },
    );
    run_steps(&mut dead_movers, &mut dead_level, Some(&mut dead), 28);
    assert_eq!(dead.inventory().health(), 0);
    assert_eq!(
        dead_level
            .sector(dead_level.sector_id(0).unwrap())
            .unwrap()
            .ceiling_height,
        8.
    );
}

#[test]
fn crushing_floors_damage_squeezed_actors_and_skip_corpses() {
    let make_level = || {
        RuntimeLevel::test_level(
            &[(0., 64.)],
            &[
                (p(100., -64.), p(100., 64.), Some(0), None, 0),
                (p(-100., 64.), p(-100., -64.), Some(0), None, 0),
            ],
            p(0., 0.),
        )
    };
    let rate = SimulationRate::new(35.).unwrap();

    let mut level = make_level();
    level.set_test_sector_tag(0, 9);
    level.set_test_line_tag(0, 9);
    level.set_test_line_special(0, 56);
    let actor = level
        .spawn_actor(RuntimeActorSpawn {
            position: p(0., 0.),
            feet_z: 16.,
            radius: 8.,
            height: 32.,
            health: 100,
            solid: true,
        })
        .unwrap();
    let mut movers = SectorMovers::new(&mut level, rate);
    movers.cross_line(&mut level, LineCrossing { line: 0, from_front: true });
    // The 32 units tall actor has no room once the floor is above 32.
    run_steps(&mut movers, &mut level, None, 40);
    assert_eq!(level.actor(actor).unwrap().health(), 80);

    let mut dead_level = make_level();
    dead_level.set_test_sector_tag(0, 9);
    dead_level.set_test_line_tag(0, 9);
    dead_level.set_test_line_special(0, 56);
    let corpse = dead_level
        .spawn_actor(RuntimeActorSpawn {
            position: p(0., 0.),
            feet_z: 16.,
            radius: 8.,
            height: 32.,
            health: 0,
            solid: true,
        })
        .unwrap();
    let mut dead_movers = SectorMovers::new(&mut dead_level, rate);
    dead_movers.cross_line(
        &mut dead_level,
        LineCrossing { line: 0, from_front: true },
    );
    run_steps(&mut dead_movers, &mut dead_level, None, 40);
    assert_eq!(dead_level.actor(corpse).unwrap().health(), 0);
    assert_eq!(
        dead_level
            .sector(dead_level.sector_id(0).unwrap())
            .unwrap()
            .floor_height,
        40.
    );
}

const CRUSHER_LINE: usize = 0;
const STOP_LINE: usize = 1;

/// A 64 unit high room whose ceiling `special` moves and 74 stops.
fn crusher_room(special: i32) -> (RuntimeLevel, PlayerBody, SectorMovers) {
    let wall = |x| (p(x, -64.), p(x, 64.), Some(0), None, 0);
    let mut level = RuntimeLevel::test_level(
        &[(0., 64.)],
        &[wall(100.), wall(140.)],
        p(0., 0.),
    );
    level.set_test_sector_tag(0, 9);
    for (line, special) in [(CRUSHER_LINE, special), (STOP_LINE, 74)] {
        level.set_test_line_tag(line, 9);
        level.set_test_line_special(line, special);
    }
    let body = PlayerBody::spawn(&level).unwrap();
    let movers =
        SectorMovers::new(&mut level, SimulationRate::new(35.).unwrap());
    (level, body, movers)
}

fn walk_over(movers: &mut SectorMovers, level: &mut RuntimeLevel, line: usize) {
    movers.cross_line(level, LineCrossing { line, from_front: true });
}

fn ceiling(level: &RuntimeLevel) -> f64 {
    level.sectors().next().unwrap().ceiling_height
}

#[test]
fn a_squeezing_crusher_slows_to_one_eighth_until_it_turns_at_the_bottom() {
    let (mut level, mut body, mut movers) = crusher_room(73);
    walk_over(&mut movers, &mut level, CRUSHER_LINE);
    run_steps(&mut movers, &mut level, Some(&mut body), 9);
    assert_eq!(ceiling(&level), 55.);
    run_steps(&mut movers, &mut level, Some(&mut body), 8);
    assert_eq!(ceiling(&level), 54.);
    assert!(body.inventory().health() < 100);

    // It stays slow when the body is gone, and rises at full speed.
    run_steps(&mut movers, &mut level, None, 8);
    assert_eq!(ceiling(&level), 53.);
    run_steps(&mut movers, &mut level, None, 45 * 8);
    assert_eq!(ceiling(&level), 8.);
    run_steps(&mut movers, &mut level, None, 4);
    assert_eq!(ceiling(&level), 12.);
}

#[test]
fn a_fast_crusher_keeps_its_speed_while_it_squeezes() {
    let (mut level, mut body, mut movers) = crusher_room(77);
    walk_over(&mut movers, &mut level, CRUSHER_LINE);
    run_steps(&mut movers, &mut level, Some(&mut body), 10);
    assert_eq!(ceiling(&level), 44.);
}

#[test]
fn silent_crusher_emits_platform_stop_only_at_its_reversal() {
    let (mut level, _, mut movers) = crusher_room(141);
    walk_over(&mut movers, &mut level, CRUSHER_LINE);

    run_steps(&mut movers, &mut level, None, 55);
    assert_eq!(level.take_sound_events().count(), 0);

    run_steps(&mut movers, &mut level, None, 1);
    let sounds: Vec<_> = level.take_sound_events().collect();
    assert_eq!(sounds.len(), 1);
    let sound = sounds.first().unwrap();
    assert_eq!(sound.effect, SoundEffect::PlatformStop);
    assert_eq!(
        sound.position,
        level.sector_sound_position(level.sector_id(0).unwrap())
    );

    run_steps(&mut movers, &mut level, None, 1);
    assert_eq!(level.take_sound_events().count(), 0);
}

#[test]
fn a_crusher_line_restarts_a_stopped_crusher_the_way_it_went() {
    let (mut level, _, mut movers) = crusher_room(73);
    walk_over(&mut movers, &mut level, CRUSHER_LINE);
    // Down to 8 and 4 units back up.
    run_steps(&mut movers, &mut level, None, 60);
    assert_eq!(ceiling(&level), 12.);
    walk_over(&mut movers, &mut level, STOP_LINE);
    run_steps(&mut movers, &mut level, None, 10);
    assert_eq!(ceiling(&level), 12.);
    walk_over(&mut movers, &mut level, CRUSHER_LINE);
    run_steps(&mut movers, &mut level, None, 10);
    assert_eq!(ceiling(&level), 22.);
}

#[test]
fn special_72_stops_above_a_body_without_hurting_it() {
    let (mut level, mut body, mut movers) = crusher_room(72);
    walk_over(&mut movers, &mut level, CRUSHER_LINE);
    run_steps(&mut movers, &mut level, Some(&mut body), 40);
    assert_eq!(ceiling(&level), 56.);
    assert_eq!(body.inventory().health(), 100);
}

/// A corridor whose middle part is a crusher, set off from the west wall.
fn crusher_corridor() -> (RuntimeLevel, SectorMovers) {
    let mut level = corridor(64., p(-100., 0.), &[]);
    level.set_test_sector_tag(DOOR, 9);
    level.set_test_line_tag(WEST_WALL, 9);
    level.set_test_line_special(WEST_WALL, 73);
    let mut movers =
        SectorMovers::new(&mut level, SimulationRate::new(35.).unwrap());
    walk_over(&mut movers, &mut level, WEST_WALL);
    (level, movers)
}

#[test]
fn a_crusher_hurts_monsters_that_only_reach_into_its_sector() {
    let (mut level, mut movers) = crusher_corridor();
    let edge = level.add_test_monster(p(-10., 0.), 3004);
    let clear = level.add_test_monster(p(-60., 0.), 3004);
    let health = |level: &RuntimeLevel, id| level.actor(id).unwrap().health();
    let (edge_health, clear_health) =
        (health(&level, edge), health(&level, clear));
    run_steps(&mut movers, &mut level, None, 16);
    assert!(health(&level, edge) < edge_health);
    assert_eq!(health(&level, clear), clear_health);
}

#[test]
fn a_crusher_hurts_a_player_at_its_edge_unless_walls_do_not_stop_them() {
    for (x, no_clipping, hurt) in
        [(-10., false, true), (-10., true, false), (-17., false, false)]
    {
        let (mut level, mut movers) = crusher_corridor();
        let mut body = body_at(64., p(x, 0.), 0.);
        if no_clipping {
            body.toggle_no_clipping();
        }
        run_steps(&mut movers, &mut level, Some(&mut body), 16);
        assert_eq!(body.inventory().health() < 100, hurt, "at {x}");
    }
}

#[test]
fn a_crusher_draws_blood_from_monsters_and_players_but_not_from_barrels() {
    const BARREL: u16 = 2035;
    let blood = |level: &RuntimeLevel| {
        let is_blood = |actor: &&crate::level::RuntimeActor| {
            actor.state().is_some_and(|state| {
                state.definition().class == ActorClass::Blood
            })
        };
        level.actors().filter(is_blood).map(|actor| actor.feet_z()).next()
    };
    for (type_id, bleeds) in [(3004, true), (BARREL, false)] {
        let (mut level, mut movers) = crusher_corridor();
        let id = level.add_test_monster(p(8., 0.), type_id);
        let before = level.actor(id).unwrap().health();
        while level.actor(id).unwrap().health() == before {
            assert_eq!(blood(&level), None);
            run_steps(&mut movers, &mut level, None, 1);
        }
        // Half way up a body of 56 units.
        assert_eq!(blood(&level), bleeds.then_some(28.));
    }
    let (mut level, mut movers) = crusher_corridor();
    let mut body = body_at(64., p(8., 0.), 0.);
    run_steps(&mut movers, &mut level, Some(&mut body), 13);
    assert!(body.inventory().health() < 100);
    assert!(blood(&level).is_some());
}

#[test]
fn ceiling_crusher_damage_plays_the_pain_sound_on_each_hit() {
    let mut level = RuntimeLevel::test_level(
        &[(0., 64.)],
        &[(p(100., -64.), p(100., 64.), Some(0), None, 0)],
        p(0., 0.),
    );
    level.set_test_sector_tag(0, 9);
    level.set_test_line_tag(0, 9);
    level.set_test_line_special(0, 6);
    let mut player = PlayerBody::spawn(&level).unwrap();
    let mut movers =
        SectorMovers::new(&mut level, SimulationRate::new(35.).unwrap());
    movers.cross_line(&mut level, LineCrossing { line: 0, from_front: true });
    run_steps(&mut movers, &mut level, Some(&mut player), 12);
    assert_eq!(player.inventory().health(), 80);
    let pains = level
        .take_sound_events()
        .filter(|event| event.effect == SoundEffect::PlayerPain)
        .count();
    assert_eq!(pains, 2);
}

// Boom's generalized ceilings and crushers.

const CEILING: i32 = 0x4000;
const WALK_MANY: i32 = 1;
const PUSH_MANY: i32 = 7;
const UP: i32 = 0x40;
const NEIGHBOUR_MODEL: i32 = 0x20;
const HIGHEST_CEILING: i32 = 0;
const LOWEST_CEILING: i32 = 1 << 7;
const NEXT_CEILING: i32 = 2 << 7;
const HIGHEST_FLOOR: i32 = 3 << 7;
const FLOOR: i32 = 4 << 7;
const UPPER_TEXTURE: i32 = 5 << 7;
const BY_24: i32 = 6 << 7;
const BY_32: i32 = 7 << 7;
const CLEAR_TYPE: i32 = 1 << 10;
const KEEP_TYPE: i32 = 2 << 10;
const COPY_TYPE: i32 = 3 << 10;
const CRUSH: i32 = 0x1000;
/// Damage 10, as Boom numbers it.
const DAMAGE: i32 = 2 << 5;
const SECRET: i32 = 0x80;

/// The corridor under Boom rules, with ceilings at 100 in the door sector,
/// 128 in room A and 96 in room B, whose floor is at 24.
fn stepped_corridor(special: i32) -> (RuntimeLevel, SectorMovers) {
    let mut level = corridor(100., p(-40., 0.), &[]);
    level.set_test_profile(CompatibilityProfile::new(
        GameFamily::Doom,
        CompatLevel::Boom,
    ));
    let room_b = level.sector_id(ROOM_B).unwrap();
    level.sector_mut(room_b).unwrap().floor_height = 24.;
    let door = level.sector_id(DOOR).unwrap();
    level.sector_mut(door).unwrap().upper_texture_height = Some(16);
    level.set_test_sector_tag(DOOR, 5);
    level.set_test_line_tag(WEST_WALL, 5);
    level.set_test_line_special(WEST_WALL, CEILING | special);
    let movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    (level, movers)
}

fn walk(level: &mut RuntimeLevel, movers: &mut SectorMovers) {
    let crossing = LineCrossing { line: WEST_WALL, from_front: true };
    movers.cross_line(level, crossing);
}

#[test]
fn ceilings_reach_every_target_in_both_directions() {
    for (target, up, down) in [
        (HIGHEST_CEILING, 128., 128.),
        (LOWEST_CEILING, 96., 96.),
        (NEXT_CEILING, 128., 96.),
        (HIGHEST_FLOOR, 24., 24.),
        (FLOOR, 0., 0.),
        (UPPER_TEXTURE, 116., 84.),
        (BY_24, 124., 76.),
        (BY_32, 132., 68.),
    ] {
        for (direction, destination) in [(UP, up), (0, down)] {
            let special = WALK_MANY | target | direction;
            let (mut level, mut movers) = stepped_corridor(special);
            assert!(movable_sectors(&level).contains(&DOOR));
            walk(&mut level, &mut movers);
            run_steps(&mut movers, &mut level, None, 110);
            assert_eq!(ceiling(&level), destination, "{special:#x}");
            assert_eq!(movers.active_count(), 0);
        }
    }
}

#[test]
fn numbered_boom_lines_lower_the_ceiling_to_a_neighbour() {
    for (special, destination) in [(201, 96.), (202, 24.)] {
        let (mut level, mut movers) = stepped_corridor(0);
        level.set_test_line_special(WEST_WALL, special);
        walk(&mut level, &mut movers);
        run_steps(&mut movers, &mut level, None, 1);
        assert_eq!(ceiling(&level), 99.);
        run_steps(&mut movers, &mut level, None, 80);
        assert_eq!(ceiling(&level), destination);
    }
}

#[test]
fn switch_186_lowers_the_floor_only_when_the_ceiling_is_busy() {
    let (mut level, mut movers) = stepped_corridor(0);
    let door = level.sector_id(DOOR).unwrap();
    level.sector_mut(door).unwrap().floor_height = 40.;
    level.set_test_line_special(WEST_WALL, 186);
    let mut body = PlayerBody::spawn(&level).unwrap();
    let floor = |level: &RuntimeLevel| level.sector(door).unwrap().floor_height;
    let count = 1;
    let line = WEST_WALL;
    let pressed = movers.use_line_from_front(&mut level, line, &mut body);
    assert_eq!(pressed, UseOutcome::CeilingsStarted { line, count });
    run_steps(&mut movers, &mut level, None, 1);
    assert_eq!((ceiling(&level), floor(&level)), (101., 40.));
    let pressed = movers.use_line_from_front(&mut level, line, &mut body);
    assert_eq!(pressed, UseOutcome::FloorsStarted { line, count });
    run_steps(&mut movers, &mut level, None, 1);
    assert_eq!((ceiling(&level), floor(&level)), (102., 39.));
}

#[test]
fn each_speed_doubles_the_one_before() {
    for (speed, travel) in [(0, 1.), (1, 2.), (2, 4.), (3, 8.)] {
        let special = WALK_MANY | BY_32 | (speed << 3);
        let (mut level, mut movers) = stepped_corridor(special);
        walk(&mut level, &mut movers);
        run_steps(&mut movers, &mut level, None, 1);
        assert_eq!(ceiling(&level), 100. - travel);
    }
}

#[test]
fn a_push_line_moves_the_ceiling_behind_it() {
    let (mut level, mut movers) = stepped_corridor(0);
    level.set_test_line_special(WEST_WALL, 0);
    level.set_test_line_special(WEST_DOOR_LINE, CEILING | PUSH_MANY | BY_24);
    assert_eq!(movable_sectors(&level), [DOOR].into());
    let mut body = PlayerBody::spawn(&level).unwrap();
    let outcome =
        movers.use_line_from_front(&mut level, WEST_DOOR_LINE, &mut body);
    assert_eq!(
        outcome,
        UseOutcome::CeilingsStarted { line: WEST_DOOR_LINE, count: 1 }
    );
    run_steps(&mut movers, &mut level, None, 60);
    assert_eq!(ceiling(&level), 76.);
}

#[test]
fn a_change_takes_the_ceiling_flat_of_the_line_or_the_neighbour() {
    let [old, room_a, room_b] =
        ["OLD", "FLATA", "FLATB"].map(|name| LumpName::parse(name).ok());
    // Room A shares its ceiling with the target, room B its floor; the
    // walked line fronts on room A.
    for (special, flat, sector_type) in [
        (HIGHEST_CEILING | UP | COPY_TYPE, room_a, SECRET),
        (HIGHEST_CEILING | UP | KEEP_TYPE, room_a, DAMAGE),
        (HIGHEST_CEILING | UP | CLEAR_TYPE, room_a, 0),
        (LOWEST_CEILING | COPY_TYPE | NEIGHBOUR_MODEL, room_b, 0),
        (HIGHEST_FLOOR | KEEP_TYPE | NEIGHBOUR_MODEL, room_b, DAMAGE),
        // Nothing around is at 68, so nothing changes.
        (BY_32 | COPY_TYPE | NEIGHBOUR_MODEL, old, DAMAGE),
    ] {
        let (mut level, mut movers) = stepped_corridor(WALK_MANY | special);
        for (index, flat, sector_type) in
            [(DOOR, old, DAMAGE), (ROOM_A, room_a, SECRET), (ROOM_B, room_b, 0)]
        {
            level.set_test_sector_light(index, 0, sector_type);
            let id = level.sector_id(index).unwrap();
            level.sector_mut(id).unwrap().ceiling_flat = flat;
        }
        assert_eq!(changing_ceiling_surfaces(&level), [DOOR].into());
        assert!(changing_floor_surfaces(&level).is_empty());
        walk(&mut level, &mut movers);
        assert_eq!(level.ceiling_flat(DOOR), old, "waits for the end");
        run_steps(&mut movers, &mut level, None, 100);
        let door = level.sectors().nth(DOOR).unwrap();
        assert_eq!(
            (door.ceiling_flat, door.special.raw),
            (flat, sector_type),
            "{special:#x}"
        );
        assert_eq!(door.floor_flat, None);
    }
}

/// A zombieman, 56 tall, in the door sector, whose floor is at `floor`.
fn stand_in_the_way(level: &mut RuntimeLevel, floor: f64) -> crate::ActorId {
    for (index, height) in [(DOOR, floor), (ROOM_B, 0.)] {
        let id = level.sector_id(index).unwrap();
        level.sector_mut(id).unwrap().floor_height = height;
    }
    let id = level.add_test_monster(p(8., 0.), 3004);
    level.set_actor_pose(id, p(8., 0.), floor);
    id
}

#[test]
fn only_a_crushing_ceiling_comes_down_on_a_body() {
    for (crush, soon, end) in [(0, 56., 56.), (CRUSH, 51., 0.)] {
        let (mut level, mut movers) =
            stepped_corridor(WALK_MANY | crush | FLOOR);
        let id = stand_in_the_way(&mut level, 0.);
        walk(&mut level, &mut movers);
        run_steps(&mut movers, &mut level, None, 49);
        assert_eq!(ceiling(&level), soon);
        assert_eq!(level.actor(id).unwrap().health() < 20, crush != 0);
        run_steps(&mut movers, &mut level, None, 100);
        assert_eq!(level.actor(id).unwrap().is_alive(), crush == 0);
        assert_eq!(ceiling(&level), end);
    }
}

#[test]
fn a_last_step_onto_a_body_is_taken_back() {
    const TURBO: i32 = 3 << 3;
    let (mut level, mut movers) =
        stepped_corridor(WALK_MANY | CRUSH | TURBO | LOWEST_CEILING);
    stand_in_the_way(&mut level, 10.);
    let room_b = level.sector_id(ROOM_B).unwrap();
    level.sector_mut(room_b).unwrap().ceiling_height = 63.;
    walk(&mut level, &mut movers);
    // Four steps of 8 units leave room; the fifth would end at 63.
    run_steps(&mut movers, &mut level, None, 5);
    assert_eq!(ceiling(&level), 68.);
    assert_eq!(movers.active_count(), 0);
}

const CRUSHER: i32 = 0x2F80;

/// [`stepped_corridor`] with a crusher line.
fn stepped_crusher(special: i32) -> (RuntimeLevel, SectorMovers) {
    let (mut level, movers) = stepped_corridor(0);
    level.set_test_line_special(WEST_WALL, CRUSHER | special);
    (level, movers)
}

#[test]
fn crushers_go_down_and_up_at_four_speeds_and_slow_at_two() {
    for (speed, travel, slows) in
        [(0, 1., true), (1, 2., true), (2, 4., false), (3, 8., false)]
    {
        let (mut level, mut movers) = stepped_crusher(WALK_MANY | speed << 3);
        assert!(movable_sectors(&level).contains(&DOOR));
        walk(&mut level, &mut movers);
        run_steps(&mut movers, &mut level, None, 1);
        assert_eq!(ceiling(&level), 100. - travel);
        // Down to 8 units above the floor and back.
        let steps = (92. / travel).ceil() as u32;
        run_steps(&mut movers, &mut level, None, steps - 1);
        assert_eq!(ceiling(&level), 8.);
        run_steps(&mut movers, &mut level, None, steps);
        assert_eq!(ceiling(&level), 100.);

        stand_in_the_way(&mut level, 0.);
        // One step into the body, and one more at the speed it then has.
        let to_body = (44. / travel).floor() as u32 + 1;
        run_steps(&mut movers, &mut level, None, to_body);
        let squeezing = ceiling(&level);
        run_steps(&mut movers, &mut level, None, 1);
        let step = if slows { 0.125 } else { travel };
        assert_eq!(squeezing - ceiling(&level), step, "speed {speed}");
    }
}

#[test]
fn a_silent_boom_crusher_makes_no_sound() {
    const SILENT: i32 = 0x40;
    const TURBO: i32 = 3 << 3;
    for (silent, sound) in [(0, Some(SoundEffect::StoneMove)), (SILENT, None)] {
        let (mut level, mut movers) =
            stepped_crusher(WALK_MANY | TURBO | silent);
        walk(&mut level, &mut movers);
        run_steps(&mut movers, &mut level, None, 30);
        let mut effects: Vec<_> =
            level.take_sound_events().map(|event| event.effect).collect();
        effects.dedup();
        assert_eq!(effects, Vec::from_iter(sound));
    }
}

#[test]
fn restarting_a_stopped_crusher_uses_up_a_boom_line_but_starts_no_new_one() {
    const WALK_ONCE: i32 = 0;
    const STOP_CRUSHER: i32 = 74;
    let (mut level, mut movers) = stepped_crusher(WALK_MANY);
    walk(&mut level, &mut movers);
    level.set_test_line_special(WEST_WALL, STOP_CRUSHER);
    walk(&mut level, &mut movers);
    run_steps(&mut movers, &mut level, None, 5);
    assert_eq!(ceiling(&level), 100.);
    level.set_test_line_special(WEST_WALL, CRUSHER | WALK_ONCE);
    walk(&mut level, &mut movers);
    assert!(!level.line(WEST_WALL).unwrap().special.is_special());
    assert_eq!(movers.active_count(), 1);
    run_steps(&mut movers, &mut level, None, 5);
    assert_eq!(ceiling(&level), 95.);
}
