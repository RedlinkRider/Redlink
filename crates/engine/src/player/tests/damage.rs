//! Damage, and the special of the sector underfoot.

use super::*;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use redlink_definitions::{GameMission, SoundEffect};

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
    let mut world = crate::World::new(map, body);

    let outcome = world.tick(PlayerCommand::default(), false);

    assert_eq!(outcome.exit_request, Some(crate::ExitKind::Normal));
    let body = world.body_mut();
    assert_eq!(body.inventory().health(), 1);
    assert_eq!(body.apply_damage(50), 0);
    assert!(body.is_alive());
}

/// What one tic on a sector of `special` does under MBF21's rules to a player
/// that `prepare` changed: the health left and the exit.
fn mbf21_tic(
    special: i32,
    prepare: impl Fn(&mut PlayerBody),
) -> (u16, Option<crate::ExitKind>) {
    let mut map = level(&[]);
    map.set_test_profile(CompatibilityProfile::new(
        GameFamily::Doom,
        CompatLevel::Mbf21,
    ));
    map.set_test_sector_light(0, 255, special);
    map.set_level_tics(1);
    let mut body = PlayerBody::spawn(&map).unwrap();
    prepare(&mut body);
    let exit = body.sector_tic(&mut map);
    (body.inventory().health(), exit)
}

#[test]
fn deadly_floors_kill_at_once_and_may_end_the_level() {
    use crate::ExitKind::{Normal, Secret};
    let bare = |_: &mut PlayerBody| {};
    let suit = |body: &mut PlayerBody| {
        body.inventory.powers.radiation_suit_tics = 100;
    };
    let invulnerable = |body: &mut PlayerBody| {
        body.inventory.powers.invulnerability_tics = 100;
    };
    assert_eq!(mbf21_tic(0x1000, bare), (0, None));
    assert_eq!(mbf21_tic(0x1000, suit), (100, None));
    assert_eq!(mbf21_tic(0x1000, invulnerable), (100, None));
    assert_eq!(mbf21_tic(0x1020, suit), (0, None));
    assert_eq!(mbf21_tic(0x1020, invulnerable), (0, None));
    assert_eq!(mbf21_tic(0x1040, bare), (0, Some(Normal)));
    assert_eq!(mbf21_tic(0x1060, suit), (0, Some(Secret)));
    let in_the_air = |body: &mut PlayerBody| {
        body.grounded = false;
        body.feet_z = 8.;
    };
    assert_eq!(mbf21_tic(0x1060, in_the_air), (100, None));
}

#[test]
fn the_exit_sector_turns_god_mode_off_except_in_boom() {
    for (compat, keeps) in
        [(CompatLevel::Doom19, false), (CompatLevel::Boom, true)]
    {
        let mut map = level(&[]);
        map.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            compat,
        ));
        map.set_test_sector_light(0, 255, 11);
        let mut body = PlayerBody::spawn(&map).unwrap();
        assert!(body.toggle_god_mode());
        let mut world = crate::World::new(map, body);

        world.tick(PlayerCommand::default(), false);

        let body = world.body_mut();
        assert_eq!(body.inventory().god_mode(), keeps);
        // Not even a telefrag hurts then.
        assert_eq!(body.apply_damage(10_000) == 0, keeps);
    }
}

#[test]
fn monster_hits_on_world_tics_push_the_player_away() {
    let mut map = level(&[]);
    map.add_test_monster(p(60., 0.), 3001);
    let mut body = PlayerBody::spawn(&map).unwrap();
    let mut movers =
        crate::SectorMovers::new(&mut map, crate::SimulationRate::DEFAULT);
    for _ in 0..350 {
        movers.tic(&mut map, Some(&mut body));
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
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.inventory.health = 200;
    body.apply_damage(30);
    assert_eq!(body.damage_count(), 30);
    body.inventory.powers.invulnerability_tics = 1;
    body.apply_damage(30);
    assert_eq!(body.damage_count(), 30);
    body.inventory.powers.invulnerability_tics = 0;

    let mut world = crate::World::new(map, body);
    for _ in 0..10 {
        world.tick(PlayerCommand::default(), false);
    }
    let body = world.body_mut();
    assert_eq!(body.damage_count(), 20);
    body.apply_damage(150);
    assert_eq!(body.damage_count(), 100);
}

#[test]
fn the_player_remembers_where_the_monster_that_hurt_them_stood() {
    let mut map = level(&[]);
    let zombieman = map.add_test_monster(p(-200.0, 0.0), 3004);
    let body = PlayerBody::spawn(&map).unwrap();
    let mut world = crate::World::new(map, body);
    for _ in 0..35 * 30 {
        world.tick(PlayerCommand::default(), false);
        if world.body().inventory().health() < 100 {
            break;
        }
    }
    let position = world.level().actor(zombieman).unwrap().position();
    let body = world.body_mut();
    assert!(body.inventory().health() < 100);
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

/// Runs `tics` world tics with `body` and returns each player sound with the
/// tic it played on, counted from 0.
fn world_tics(
    map: &mut RuntimeLevel,
    body: &mut PlayerBody,
    tics: u32,
) -> Vec<(u32, SoundEffect)> {
    let mut movers =
        crate::SectorMovers::new(map, crate::SimulationRate::DEFAULT);
    let mut sounds = Vec::new();
    for tic in 0..tics {
        movers.tic(map, Some(body));
        sounds.extend(map.take_sound_events().map(|event| (tic, event.effect)));
    }
    sounds
}

/// The sound drained on each of `tics` world tics after a blow, counted from 0
/// on the blow's own tic.
fn drained_sounds(
    body: &mut PlayerBody,
    map: &RuntimeLevel,
    tics: u32,
) -> Vec<(u32, SoundEffect)> {
    (0..tics)
        .filter_map(|tic| body.take_damage_sound(map).map(|sound| (tic, sound)))
        .collect()
}

#[test]
fn a_damaging_floor_plays_the_pain_sound_on_each_hit() {
    let mut map = level(&[]);
    map.set_test_sector_light(0, 255, 5);
    let mut body = PlayerBody::spawn(&map).unwrap();
    let sounds = world_tics(&mut map, &mut body, 40);
    assert_eq!(
        sounds,
        [(0, SoundEffect::PlayerPain), (32, SoundEffect::PlayerPain)]
    );
}

#[test]
fn lethal_floor_damage_plays_the_death_sound_ten_tics_after_the_blow() {
    let mut map = level(&[]);
    map.set_test_sector_light(0, 255, 5);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.inventory.health = 5;
    let sounds = world_tics(&mut map, &mut body, 40);
    assert!(!body.is_alive());
    assert_eq!(sounds, [(10, SoundEffect::PlayerDeath)]);
}

#[test]
fn a_gib_death_plays_the_slop_sound_five_tics_after_the_blow_and_no_scream() {
    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.apply_damage(250);
    assert_eq!(
        drained_sounds(&mut body, &map, 20),
        [(5, SoundEffect::Monster("DSSLOP"))]
    );
}

#[test]
fn commercial_overkill_below_minus_fifty_plays_the_high_death_sound() {
    let mut map = level(&[]);
    map.set_mission(GameMission::DoomII);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.apply_damage(160);
    assert_eq!(
        drained_sounds(&mut body, &map, 20),
        [(10, SoundEffect::PlayerDeathHigh)]
    );

    let mut body = PlayerBody::spawn(&map).unwrap();
    body.apply_damage(150);
    assert_eq!(
        drained_sounds(&mut body, &map, 20),
        [(10, SoundEffect::PlayerDeath)]
    );

    let map = level(&[]);
    let mut body = PlayerBody::spawn(&map).unwrap();
    body.apply_damage(160);
    assert_eq!(
        drained_sounds(&mut body, &map, 20),
        [(10, SoundEffect::PlayerDeath)]
    );
}

#[test]
fn god_mode_and_invulnerability_play_no_damage_sound() {
    let mut map = level(&[]);
    map.set_test_sector_light(0, 255, 5);
    let mut body = PlayerBody::spawn(&map).unwrap();
    assert!(body.toggle_god_mode());
    assert!(world_tics(&mut map, &mut body, 40).is_empty());
    body.apply_damage(50);
    assert!(drained_sounds(&mut body, &map, 20).is_empty());
}

#[test]
fn a_monster_hit_plays_the_pain_sound_on_the_tic_it_lands() {
    let mut map = level(&[]);
    map.add_test_monster(p(60., 0.), 3001);
    let mut body = PlayerBody::spawn(&map).unwrap();
    let mut movers =
        crate::SectorMovers::new(&mut map, crate::SimulationRate::DEFAULT);
    for _ in 0..350 {
        movers.tic(&mut map, Some(&mut body));
        let pains = map
            .take_sound_events()
            .filter(|event| event.effect == SoundEffect::PlayerPain)
            .count();
        if body.inventory().health() < 100 {
            assert_eq!(pains, 1);
            return;
        }
        assert_eq!(pains, 0);
    }
    panic!("the imp never hit the player");
}
