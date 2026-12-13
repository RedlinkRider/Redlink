//! Damage, and the special of the sector underfoot.

use super::*;

#[test]
fn player_damage_applies_armor_invulnerability_and_death() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.inventory.armor = 10;
    body.inventory.armor_class = 1;

    assert_eq!(body.apply_damage(20), 14);
    assert_eq!((body.inventory.health(), body.inventory.armor()), (86, 4));

    body.inventory.powers.invulnerability_tics = 1;
    assert_eq!(body.apply_damage(50), 0);
    body.inventory.powers.invulnerability_tics = 0;
    assert_eq!(body.apply_damage(100), 86);
    assert!(!body.is_alive());
    assert_eq!(body.inventory().health(), 0);
    assert_eq!(body.apply_damage(10), 0);
}

#[test]
fn god_mode_restores_health_ignores_damage_and_lasts_to_the_next_level() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.apply_damage(30);

    assert!(body.toggle_god_mode());
    assert_eq!(body.inventory().health(), 100);
    assert_eq!(body.apply_damage(50), 0);
    assert_eq!(body.damage_count(), 30);
    assert!(body.inventory_for_next_level().god_mode());

    assert!(body.apply_damage(1000) > 0);
    assert!(!body.is_alive());

    let mut body = PlayerBody::spawn(&map).unwrap();
    assert!(body.toggle_god_mode());
    assert!(!body.toggle_god_mode());
    assert_eq!(body.apply_damage(50), 50);
}

/// Runs the sector special for world tics `from..to` of level time.
fn sector_tics(
    body: &mut PlayerBody,
    map: &mut RuntimeLevel,
    from: u32,
    to: u32,
) {
    for tic in from..to {
        map.set_level_tics(tic);
        body.sector_tic(map);
    }
}

#[test]
fn sector_hazards_damage_every_32_tics_of_level_time_and_respect_suits() {
    let mut map = level(&[]);
    map.set_test_sector_light(0, 255, 5);
    let mut body = PlayerBody::spawn(&map).unwrap();
    sector_tics(&mut body, &mut map, 1, 32);
    assert_eq!(body.inventory().health(), 100);
    sector_tics(&mut body, &mut map, 32, 33);
    assert_eq!(body.inventory().health(), 90);
    sector_tics(&mut body, &mut map, 33, 64);
    assert_eq!(body.inventory().health(), 90);

    body.inventory.powers.radiation_suit_tics = 100;
    sector_tics(&mut body, &mut map, 64, 96);
    assert_eq!(body.inventory().health(), 90);
}

#[test]
fn a_suit_leaks_about_five_hits_in_256_at_random() {
    const HITS: u32 = 20_000;
    let mut map = level(&[]);
    map.set_test_sector_light(0, 255, 4);
    let mut body = PlayerBody::spawn(&map).unwrap();
    let mut leaks = Vec::new();
    for hit in 0..HITS {
        body.inventory.powers.radiation_suit_tics = 100;
        body.inventory.health = 100;
        sector_tics(&mut body, &mut map, hit * 32, hit * 32 + 32);
        match body.inventory().health() {
            100 => {}
            80 => leaks.push(hit),
            health => panic!("{health}"),
        }
    }
    let rate = leaks.len() as f64 / f64::from(HITS);
    assert!((0.016..0.023).contains(&rate), "{rate}");
    let gaps: std::collections::BTreeSet<_> =
        leaks.windows(2).map(|pair| pair[1] - pair[0]).collect();
    assert!(gaps.len() > 20, "{gaps:?}");
}

#[test]
fn exit_sector_requests_an_exit_when_health_reaches_ten() {
    let mut map = level(&[]);
    map.set_test_sector_light(0, 255, 11);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.apply_damage(90);
    let mut movers =
        crate::SectorMovers::new(&mut map, crate::SimulationRate::DEFAULT);

    let outcome = crate::step_player(
        &mut map,
        &mut movers,
        &mut body,
        PlayerCommand::default(),
        false,
        1.0 / TIC_RATE,
    );

    assert_eq!(outcome.exit_request, Some(crate::ExitKind::Normal));
    assert_eq!(body.inventory().health(), 1);
    assert_eq!(body.apply_damage(50), 0);
    assert!(body.is_alive());
}

#[test]
fn the_exit_sector_turns_god_mode_off() {
    let mut map = level(&[]);
    map.set_test_sector_light(0, 255, 11);
    let mut body = PlayerBody::spawn(&map).unwrap();
    assert!(body.toggle_god_mode());
    let mut movers =
        crate::SectorMovers::new(&mut map, crate::SimulationRate::DEFAULT);

    crate::step_player(
        &mut map,
        &mut movers,
        &mut body,
        PlayerCommand::default(),
        false,
        1.0 / TIC_RATE,
    );

    assert!(!body.inventory().god_mode());
}

#[test]
fn monster_hits_on_world_tics_push_the_player_away() {
    let mut map = level(&[]);
    map.add_test_monster(p(60., 0.), 3001);
    let mut body = PlayerBody::spawn(&map).unwrap();
    let mut movers =
        crate::SectorMovers::new(&mut map, crate::SimulationRate::DEFAULT);
    for _ in 0..350 {
        movers.advance(&mut map, Some(&mut body), 1.0 / 35.0);
        if body.inventory().health() < 100 {
            break;
        }
    }
    let lost = 100 - body.inventory().health();
    assert!(lost > 0);
    // The imp's claw pushes `lost` times 12.5 over the player's mass of 100
    // map units per tic, 35 tics per second.
    let expected = -f64::from(lost) * 12.5 / 100. * 35.;
    assert!((body.velocity.x - expected).abs() < 1e-9, "{:?}", body.velocity);
    assert!(body.velocity.y.abs() < 1e-9);
}

#[test]
fn damage_adds_to_the_pain_flash_up_to_100_and_fades_once_a_tic() {
    let mut map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.inventory.health = 200;
    body.apply_damage(30);
    assert_eq!(body.damage_count(), 30);
    body.inventory.powers.invulnerability_tics = 1;
    body.apply_damage(30);
    assert_eq!(body.damage_count(), 30);
    body.inventory.powers.invulnerability_tics = 0;

    let mut movers =
        crate::SectorMovers::new(&mut map, crate::SimulationRate::DEFAULT);
    for _ in 0..10 {
        crate::step_player(
            &mut map,
            &mut movers,
            &mut body,
            PlayerCommand::default(),
            false,
            1.0 / TIC_RATE,
        );
    }
    assert_eq!(body.damage_count(), 20);
    body.apply_damage(150);
    assert_eq!(body.damage_count(), 100);
}

#[test]
fn the_player_remembers_where_the_monster_that_hurt_them_stood() {
    let mut map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    let zombieman = map.add_test_monster(p(-200.0, 0.0), 3004);
    let mut movers =
        crate::SectorMovers::new(&mut map, crate::SimulationRate::DEFAULT);
    for _ in 0..35 * 30 {
        crate::step_player(
            &mut map,
            &mut movers,
            &mut body,
            PlayerCommand::default(),
            false,
            1.0 / TIC_RATE,
        );
        if body.inventory().health() < 100 {
            break;
        }
    }
    assert!(body.inventory().health() < 100);
    let position = map.actor(zombieman).unwrap().position();
    assert_eq!(body.attacker(), Some(position));

    body.apply_damage(1);
    assert_eq!(body.attacker(), None);
}

#[test]
fn the_damage_count_takes_the_full_damage_even_past_the_health_left() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.inventory.health = 5;
    assert_eq!(body.apply_damage(30), 5);
    assert_eq!(body.damage_count(), 30);
}

#[test]
fn a_secret_sector_counts_once_when_stood_in() {
    let mut map = level(&[]);
    map.set_test_sector_light(0, 255, 9);
    let mut body = PlayerBody::spawn(&map).unwrap();
    sector_tics(&mut body, &mut map, 1, 40);
    assert_eq!(map.secret_totals().0, 1);
    assert_eq!(body.inventory().health(), 100);
}
