use super::*;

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
        let mut movers = SectorMovers::new(&level, rate);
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
    let mut movers = SectorMovers::new(&level, rate);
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
    let mut movers = SectorMovers::new(&level, rate);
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
    let mut dead_movers = SectorMovers::new(&dead_level, rate);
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
            &[(p(100., -64.), p(100., 64.), Some(0), None, 0)],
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
    let mut movers = SectorMovers::new(&level, rate);
    movers.cross_line(
        &mut level,
        crate::LineCrossing { line: 0, from_front: true },
    );
    run_steps(&mut movers, &mut level, None, 24);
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
    let mut dead_movers = SectorMovers::new(&dead_level, rate);
    dead_movers.cross_line(
        &mut dead_level,
        crate::LineCrossing { line: 0, from_front: true },
    );
    run_steps(&mut dead_movers, &mut dead_level, None, 24);
    assert_eq!(dead_level.actor(corpse).unwrap().health(), 0);
    assert_eq!(
        dead_level
            .sector(dead_level.sector_id(0).unwrap())
            .unwrap()
            .floor_height,
        24.
    );
}
