use crate::level::{ActorId, MapPoint, RuntimeLevel, SightBody};
use redlink_definitions::actors::{ActorClass, StateLabel};

const IMP: u16 = 3001;

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

/// An open room with an imp at the origin and, when `wall` is set, a
/// one-sided line across `x = 128`.
fn room(wall: bool) -> (RuntimeLevel, ActorId) {
    let mut lines = vec![
        (point(-512., -512.), point(512., -512.), Some(0), None, 0),
        (point(512., -512.), point(512., 512.), Some(0), None, 0),
        (point(512., 512.), point(-512., 512.), Some(0), None, 0),
        (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
    ];
    if wall {
        lines.push((point(128., -64.), point(128., 64.), Some(0), None, 0));
    }
    let mut level =
        RuntimeLevel::test_level(&[(0., 128.)], &lines, point(0., 0.));
    let id = level.add_test_monster(point(0., 0.), IMP);
    (level, id)
}

fn player_at(x: f64) -> SightBody {
    SightBody { position: point(x, 0.), feet_z: 0., height: 56. }
}

fn missiles(level: &RuntimeLevel) -> Vec<ActorId> {
    level
        .actors()
        .filter(|actor| {
            actor
                .state()
                .is_some_and(|state| state.class() == ActorClass::DoomImpBall)
        })
        .map(|actor| actor.id())
        .collect()
}

#[test]
fn imps_throw_fireballs_that_fly_to_the_player_for_3_to_24_damage() {
    let (mut level, _) = room(false);
    let mut hits = Vec::new();
    let mut fireballs = 0;
    for _ in 0..1050 {
        level.step_actors(Some(player_at(300.)));
        hits.extend(level.take_player_damage());
        fireballs = fireballs.max(missiles(&level).len());
    }
    assert!(fireballs > 0);
    assert!(!hits.is_empty());
    assert!(hits.iter().all(|&hit| (3..=24).contains(&hit) && hit % 3 == 0));
}

#[test]
fn an_imp_next_to_the_player_claws_instead_of_throwing() {
    let (mut level, _) = room(false);
    let mut hits = Vec::new();
    for _ in 0..350 {
        level.step_actors(Some(player_at(40.)));
        hits.extend(level.take_player_hits());
        assert!(missiles(&level).is_empty());
    }
    assert!(!hits.is_empty());
    assert!(hits.iter().all(|hit| hit.inflictor.position == point(0., 0.)));
}

#[test]
fn fireball_hits_name_the_fireball_as_the_inflictor() {
    let (mut level, _) = room(false);
    let mut hits = Vec::new();
    for _ in 0..1050 {
        level.step_actors(Some(player_at(300.)));
        hits.extend(level.take_player_hits());
    }
    assert!(!hits.is_empty());
    assert!(hits.iter().all(|hit| hit.inflictor.position.x > 200.));
}

#[test]
fn a_monster_missile_does_not_hit_its_target_as_a_player_at_spawn() {
    let (mut level, imp) = room(false);
    let target = SightBody { position: point(12., 0.), ..player_at(0.) };
    let missile = level
        .spawn_missile(
            imp,
            ActorClass::DoomImpBall,
            target,
            Some(player_at(300.)),
        )
        .unwrap();
    assert_eq!(
        level.actor(missile).unwrap().state().unwrap().label().unwrap(),
        StateLabel::Spawn
    );
    assert!(level.take_player_hits().is_empty());
    let sounds: Vec<_> = level.take_sound_events().collect();
    assert_eq!(sounds.len(), 1);
    assert_eq!(sounds[0].effect.digital_lump(), "DSFIRSHT");
}

#[test]
fn a_monster_missile_can_hit_the_player_at_spawn_while_aiming_elsewhere() {
    let (mut level, imp) = room(false);
    let missile = level
        .spawn_missile(
            imp,
            ActorClass::DoomImpBall,
            player_at(300.),
            Some(player_at(12.)),
        )
        .unwrap();
    assert_eq!(
        level.actor(missile).unwrap().state().unwrap().label().unwrap(),
        StateLabel::Death
    );
    assert_eq!(level.take_player_hits().len(), 1);
    let sounds: Vec<_> = level.take_sound_events().collect();
    assert_eq!(
        sounds
            .iter()
            .map(|event| event.effect.digital_lump())
            .collect::<Vec<_>>(),
        ["DSFIRXPL", "DSFIRSHT"]
    );
}

/// Fires a fireball from the imp at `target`, then flies it with no player
/// until it is gone, returning its labels on the way.
fn fly(
    level: &mut RuntimeLevel,
    imp: ActorId,
    target: SightBody,
) -> Vec<StateLabel> {
    level.spawn_missile(imp, ActorClass::DoomImpBall, target, None);
    let fireball = missiles(level)[0];
    let mut labels = Vec::new();
    for _ in 0..200 {
        let Some(actor) = level.actor(fireball) else { break };
        labels.push(actor.state().unwrap().label().unwrap());
        level.step_actors(None);
    }
    assert!(level.actor(fireball).is_none());
    labels
}

#[test]
fn fireballs_explode_on_walls_and_floors_and_then_vanish() {
    let (mut level, imp) = room(true);
    let labels = fly(&mut level, imp, player_at(300.));
    assert!(labels.contains(&StateLabel::Death));
    assert!(level.take_player_damage().is_empty());

    let (mut level, imp) = room(false);
    let below = SightBody { feet_z: -400., ..player_at(400.) };
    let labels = fly(&mut level, imp, below);
    assert!(labels.contains(&StateLabel::Death));
}

#[test]
fn fireballs_use_fast_speed_on_nightmare_or_with_fast_monsters() {
    use crate::level::SkillLevel;

    for (skill, fast, respawn, speed) in [
        (SkillLevel::Medium, false, false, 10.),
        (SkillLevel::Medium, false, true, 10.),
        (SkillLevel::Medium, true, false, 20.),
        (SkillLevel::Nightmare, false, false, 20.),
    ] {
        let (mut level, imp) = room(false);
        level.set_test_skill(skill);
        level.set_test_monster_options(fast, respawn);
        level.spawn_missile(
            imp,
            ActorClass::DoomImpBall,
            player_at(300.),
            Some(player_at(300.)),
        );
        let fireball = missiles(&level)[0];
        let momentum = level.actor(fireball).unwrap().momentum;
        assert_eq!(momentum[0], speed);
    }
}

/// Whether a fireball at `x` flying at `speed` along x crosses the wall at
/// `x = 128` within three tics.
fn crosses_wall(x: f64, speed: f64, positive_only: bool) -> bool {
    let (mut level, imp) = room(true);
    let mut flags = level.profile().flags;
    flags.positive_moves_split_only = positive_only;
    level.set_compatibility_flags(flags);
    level.spawn_missile(
        imp,
        ActorClass::DoomImpBall,
        player_at(300.),
        Some(player_at(300.)),
    );
    let fireball = missiles(&level)[0];
    let feet_z = level.actor(fireball).unwrap().feet_z;
    assert!(level.set_actor_pose(fireball, point(x, 0.), feet_z));
    level.actor_mut(fireball).unwrap().momentum = [speed, 0., 0.];
    for _ in 0..3 {
        level.step_actors(None);
    }
    let actor = level.actor(fireball).unwrap();
    actor.state().unwrap().label().unwrap() != StateLabel::Death
        && (actor.position().x - 128.).signum() != (x - 128.).signum()
}

#[test]
fn fast_fireballs_skip_thin_walls_only_flying_west_or_south() {
    // A fireball 12 units wide moving 20 a tic leaves gaps its box never
    // covers unless the move is halved.
    assert!(!crosses_wall(101., 20., true));
    assert!(crosses_wall(155., -20., true));
    assert!(!crosses_wall(155., -20., false));
}

#[test]
fn a_rocket_fired_into_a_wall_explodes_half_a_move_ahead() {
    let (mut level, _) = room(true);
    let player = SightBody { position: point(117., 0.), ..player_at(0.) };
    let rocket = level
        .fire_player_missile(player, (0., 0.0), ActorClass::Rocket)
        .unwrap();
    let actor = level.actor(rocket).unwrap();
    assert_eq!(actor.state().unwrap().label().unwrap(), StateLabel::Death);
    // Rockets fly 20 a tic.
    assert_eq!(actor.position(), point(127., 0.));
    let sounds: Vec<_> = level.take_sound_events().collect();
    assert_eq!(
        sounds
            .iter()
            .map(|event| event.effect.digital_lump())
            .collect::<Vec<_>>(),
        ["DSBAREXP", "DSRLAUNC"]
    );
}

#[test]
fn a_rocket_with_no_target_flies_where_the_player_looks() {
    let (mut level, _) = room(true);
    let player = SightBody { position: point(-100., 0.), ..player_at(0.) };
    for slope in [0.0, 0.5, -0.25] {
        let rocket = level
            .fire_player_missile(player, (180., slope), ActorClass::Rocket)
            .unwrap();
        // Rockets fly 20 a tic.
        let rise = level.actor(rocket).unwrap().momentum[2];
        assert!((rise - 20.0 * slope).abs() < 1e-9, "{slope}: {rise}");
    }
}

/// Where a missile of `class` ends that flies level along x from `feet_z`
/// toward a floor `step` units up at `x = 100`, if it explodes by then.
fn explosion_at_step(
    class: ActorClass,
    feet_z: f64,
    step: f64,
) -> Option<(MapPoint, f64)> {
    let lines = [
        (point(-512., -512.), point(512., -512.), Some(0), None, 0),
        (point(512., -512.), point(512., 512.), Some(0), None, 0),
        (point(512., 512.), point(-512., 512.), Some(0), None, 0),
        (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
        (point(100., -512.), point(100., 512.), Some(0), Some(1), 0),
    ];
    let mut level = RuntimeLevel::test_level(
        &[(0., 256.), (step, 256.)],
        &lines,
        point(0., 0.),
    );
    let player = SightBody { feet_z: feet_z - 32., ..player_at(0.) };
    let missile = level.fire_player_missile(player, (0., 0.0), class).unwrap();
    for _ in 0..12 {
        level.step_actors(None);
        let actor = level.actor(missile)?;
        if actor.state()?.label().unwrap() == StateLabel::Death {
            return Some((actor.position(), actor.feet_z()));
        }
    }
    None
}

#[test]
fn missiles_explode_against_a_step_instead_of_climbing_it() {
    for class in
        [ActorClass::PlasmaBall, ActorClass::Rocket, ActorClass::DoomImpBall]
    {
        for step in [8., 24., 64.] {
            let (at, z) = explosion_at_step(class, 4., step).unwrap();
            assert!(at.x < 100., "{class:?} at {}", at.x);
            assert_eq!(z, 4., "{class:?} at a step of {step}");
        }
        assert!(explosion_at_step(class, 8., 8.).is_none(), "{class:?}");
        assert!(explosion_at_step(class, 40., 24.).is_none(), "{class:?}");
    }
}

#[test]
fn a_wall_below_the_sky_behind_it_swallows_shots_in_doom_alone() {
    use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
    for (compat, below) in
        [(CompatLevel::Doom19, true), (CompatLevel::Boom, false)]
    {
        let (mut level, _) = room(false);
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            compat,
        ));
        let sector = level.sector_id(0).unwrap();
        let ceiling = level.sector(sector).unwrap().ceiling_height;
        assert!(!level.swallows_shots(sector, ceiling + 1.));
        level.sector_mut(sector).unwrap().ceiling_flat =
            redlink_resources::LumpName::parse("F_SKY1").ok();
        assert!(level.swallows_shots(sector, ceiling + 1.));
        assert_eq!(level.swallows_shots(sector, ceiling), below);
    }
}

#[test]
fn a_flat_that_a_wad_makes_a_sky_swallows_shots() {
    let (mut level, _) = room(false);
    let clouds = redlink_resources::LumpName::parse("F_CLOUDS").unwrap();
    let sector = level.sector_id(0).unwrap();
    level.sector_mut(sector).unwrap().ceiling_flat = Some(clouds);
    assert!(!level.has_sky_ceiling(sector));
    level.patch_test_definitions(|game| game.add_sky_flat(clouds));
    assert!(level.has_sky_ceiling(sector));
}

#[test]
fn a_missile_a_patch_gives_gravity_falls_and_so_does_its_explosion() {
    let (mut level, shooter) = room(true);
    level.patch_test_definitions(|game| {
        let mut ball = *game.actor(ActorClass::DoomImpBall);
        ball.flags.no_gravity = false;
        let number = ActorClass::DoomImpBall.thing_number().unwrap();
        game.replace_thing(number, ball);
    });
    let aim = SightBody { feet_z: 400., ..player_at(500.) };
    let ball = level
        .spawn_missile(shooter, ActorClass::DoomImpBall, aim, None)
        .unwrap();
    let pose = |level: &RuntimeLevel| {
        let ball = level.actor(ball)?;
        Some((ball.feet_z, ball.momentum[2], ball.flags().missile))
    };
    let (start, rise, _) = pose(&level).unwrap();
    level.step_actors(None);
    assert_eq!(pose(&level), Some((start + rise, rise - 1., true)));

    // It meets the wall in the air and explodes there.
    let burst = loop {
        level.step_actors(None);
        let now = pose(&level).unwrap();
        if !now.2 {
            break now;
        }
    };
    assert!(burst.0 > 8. && burst.1 == 0.);
    for _ in 0..3 {
        level.step_actors(None);
    }
    assert!(pose(&level).unwrap().0 < burst.0);
}
