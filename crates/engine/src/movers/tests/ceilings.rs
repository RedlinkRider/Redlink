use super::*;
use redlink_definitions::actors::ActorClass;

#[test]
fn compound_ceiling_action_reserves_the_classic_slot_before_trying_the_floor() {
    let boundaries = [(p(64., -64.), p(64., 64.), Some(0), Some(1), 4)];
    for (profile, expected) in
        [(CompatLevel::Doom19, 32.), (CompatLevel::Boom, 31.)]
    {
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
        level.set_test_line_special(0, 40);
        let rate = SimulationRate::new(35.).unwrap();
        let mut movers = SectorMovers::new(&mut level, rate);
        movers.cross_line(
            &mut level,
            crate::LineCrossing { line: 0, from_front: true },
        );
        assert!(!level.line(0).unwrap().special.is_special());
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
    movers.cross_line(
        &mut level,
        crate::LineCrossing { line: 0, from_front: true },
    );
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
    movers.cross_line(
        &mut level,
        crate::LineCrossing { line: 0, from_front: true },
    );
    run_steps(&mut movers, &mut level, Some(&mut body), 9);
    assert_eq!(level.sectors().next().unwrap().ceiling_height, 56.);
    run_steps(&mut movers, &mut level, None, 4);
    assert_eq!(level.sectors().next().unwrap().ceiling_height, 55.5);
    movers.cross_line(
        &mut level,
        crate::LineCrossing { line: 1, from_front: true },
    );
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
    movers.cross_line(
        &mut level,
        crate::LineCrossing { line: 0, from_front: true },
    );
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
        crate::LineCrossing { line: 0, from_front: true },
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
    movers.cross_line(
        &mut level,
        crate::LineCrossing { line: 0, from_front: true },
    );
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
        crate::LineCrossing { line: 0, from_front: true },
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
    movers.cross_line(level, crate::LineCrossing { line, from_front: true });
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
    assert_eq!(sound.effect, redlink_definitions::SoundEffect::PlatformStop);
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
    movers.cross_line(
        &mut level,
        crate::LineCrossing { line: 0, from_front: true },
    );
    run_steps(&mut movers, &mut level, Some(&mut player), 12);
    assert_eq!(player.inventory().health(), 80);
    let pains = level
        .take_sound_events()
        .filter(|event| {
            event.effect == redlink_definitions::SoundEffect::PlayerPain
        })
        .count();
    assert_eq!(pains, 2);
}
