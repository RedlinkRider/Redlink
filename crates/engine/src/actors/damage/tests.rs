use crate::level::{ActorId, ActorTarget, MapPoint, RuntimeLevel, SightBody};
use redlink_definitions::actors::{ActorClass, StateLabel};
use redlink_definitions::{GameDefinitions, MiscDefinition};

const ZOMBIEMAN: u16 = 3004;

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

fn room() -> (RuntimeLevel, ActorId) {
    let lines = [
        (point(-512., -512.), point(512., -512.), Some(0), None, 0),
        (point(512., -512.), point(512., 512.), Some(0), None, 0),
        (point(512., 512.), point(-512., 512.), Some(0), None, 0),
        (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
    ];
    let mut level =
        RuntimeLevel::test_level(&[(0., 128.)], &lines, point(-300., 0.));
    let id = level.add_test_monster(point(0., 0.), ZOMBIEMAN);
    (level, id)
}

fn player() -> SightBody {
    SightBody { position: point(-300., 0.), feet_z: 0., height: 56. }
}

fn label(level: &RuntimeLevel, id: ActorId) -> StateLabel {
    level.actor(id).unwrap().state().unwrap().label().unwrap()
}

#[test]
fn the_player_hurting_an_idle_monster_wakes_it_against_the_player() {
    let (mut level, id) = room();
    assert_eq!(level.damage_actor(id, 1, Some(player())), Some(1));
    let actor = level.actor(id).unwrap();
    assert_eq!(actor.target, Some(ActorTarget::Player));
    assert!(matches!(label(&level, id), StateLabel::See | StateLabel::Pain));
}

#[test]
fn damage_without_an_attacker_targets_nobody() {
    let (mut level, id) = room();
    level.damage_actor(id, 1, None);
    assert_eq!(level.actor(id).unwrap().target, None);
}

#[test]
fn pain_follows_some_hits_by_the_pain_chance_and_marks_the_monster() {
    let (mut level, id) = room();
    let mut pains = 0;
    for _ in 0..19 {
        level.actor_mut(id).unwrap().state = crate::level::ActorState::enter(
            level.definitions(),
            level.actor(id).unwrap().state().unwrap().class(),
            StateLabel::See,
        );
        level.damage_actor(id, 1, None);
        if label(&level, id) == StateLabel::Pain {
            pains += 1;
            assert!(level.actor(id).unwrap().just_hit);
        }
    }
    // A zombieman's pain chance is 200 in 256.
    assert!((10..19).contains(&pains), "{pains}");
}

#[test]
fn a_hurt_monster_fires_at_its_next_missile_check_despite_reaction_time() {
    let (mut level, id) = room();
    let actor = level.actor_mut(id).unwrap();
    actor.just_hit = true;
    actor.reaction_time = 8;
    assert!(level.decides_missile_attack(id, player(), None));
    assert!(!level.decides_missile_attack(id, player(), None));
}

#[test]
fn dead_monsters_take_no_more_damage() {
    let (mut level, id) = room();
    assert_eq!(level.damage_actor(id, 30, Some(player())), Some(20));
    assert_eq!(level.damage_actor(id, 5, Some(player())), Some(0));
}

#[test]
fn a_killed_monster_dies_shrinks_and_stops_blocking_when_it_falls() {
    let (mut level, id) = room();
    level.damage_actor(id, 20, Some(player()));
    let corpse = level.actor(id).unwrap();
    assert_eq!(label(&level, id), StateLabel::Death);
    assert_eq!(corpse.height(), 14.);
    assert!(corpse.is_solid());
    for _ in 0..35 {
        level.step_actors(Some(player()));
    }
    assert_eq!(label(&level, id), StateLabel::Death);
    assert!(!level.actor(id).unwrap().is_solid());
}

#[test]
fn a_hit_beyond_twice_the_spawn_health_gibs_the_monster() {
    // A zombieman spawns with 20 health.
    for (damage, death) in [(40, StateLabel::Death), (41, StateLabel::XDeath)] {
        let (mut level, id) = room();
        level.damage_actor(id, damage, Some(player()));
        assert_eq!(label(&level, id), death);
    }
}

#[test]
fn dead_monsters_stop_attacking() {
    let (mut level, id) = room();
    level.damage_actor(id, 1, Some(player()));
    level.damage_actor(id, 19, Some(player()));
    for _ in 0..350 {
        level.step_actors(Some(player()));
    }
    assert!(level.take_player_damage().is_empty());
}

#[test]
fn every_counted_monster_death_adds_a_kill_in_single_player() {
    let (mut level, id) = room();
    let other = level.add_test_monster(point(200., 0.), ZOMBIEMAN);
    assert_eq!(level.kill_totals(), (0, 2));
    level.damage_actor(id, 20, Some(player()));
    assert_eq!(level.kill_totals(), (1, 2));
    // Classic Doom credits the player with deaths it did not cause too.
    level.damage_actor(other, 20, None);
    assert_eq!(level.kill_totals(), (2, 2));
}

const IMP: u16 = 3001;

fn target(level: &RuntimeLevel, id: ActorId) -> Option<ActorTarget> {
    level.actor(id).unwrap().target
}

#[test]
fn a_monster_hurt_by_another_targets_it_and_wakes() {
    let (mut level, zombieman) = room();
    let imp = level.add_test_monster(point(200., 0.), IMP);
    level.damage_by_actor(zombieman, 1, imp, None);
    assert_eq!(target(&level, zombieman), Some(ActorTarget::Actor(imp)));
    assert_eq!(level.actor(zombieman).unwrap().threshold, 100);
    assert!(matches!(
        label(&level, zombieman),
        StateLabel::See | StateLabel::Pain
    ));
}

#[test]
fn the_threshold_keeps_the_target_until_it_runs_out() {
    let (mut level, zombieman) = room();
    let imp = level.add_test_monster(point(200., 0.), IMP);
    level.damage_by_actor(zombieman, 1, imp, None);
    level.damage_actor(zombieman, 1, Some(player()));
    assert_eq!(target(&level, zombieman), Some(ActorTarget::Actor(imp)));
    level.actor_mut(zombieman).unwrap().threshold = 0;
    level.damage_actor(zombieman, 1, Some(player()));
    assert_eq!(target(&level, zombieman), Some(ActorTarget::Player));
}

const ARCHVILE: u16 = 64;

#[test]
fn a_hurt_archvile_retargets_whatever_its_threshold() {
    let (mut level, _) = room();
    let imp = level.add_test_monster(point(200., 0.), IMP);
    let vile = level.add_test_monster(point(-100., 100.), ARCHVILE);
    level.damage_by_actor(vile, 1, imp, None);
    level.damage_actor(vile, 1, Some(player()));
    assert_eq!(target(&level, vile), Some(ActorTarget::Player));
}

#[test]
fn nothing_retargets_toward_an_archvile_that_hurt_it() {
    let (mut level, zombieman) = room();
    let vile = level.add_test_monster(point(200., 0.), ARCHVILE);
    level.damage_by_actor(zombieman, 1, vile, None);
    assert_eq!(target(&level, zombieman), None);
}

#[test]
fn hurting_itself_does_not_retarget_a_monster() {
    let (mut level, zombieman) = room();
    level.damage_by_actor(zombieman, 1, zombieman, None);
    assert_eq!(target(&level, zombieman), None);
    assert_eq!(level.actor(zombieman).unwrap().threshold, 0);
}

#[test]
fn chase_counts_the_threshold_down_and_clears_it_when_the_target_dies() {
    let (mut level, zombieman) = room();
    let imp = level.add_test_monster(point(200., 0.), IMP);
    level.damage_by_actor(zombieman, 1, imp, None);
    level.chase(zombieman, None);
    assert_eq!(level.actor(zombieman).unwrap().threshold, 99);
    level.damage_actor(imp, 1000, None);
    level.chase(zombieman, None);
    assert_eq!(level.actor(zombieman).unwrap().threshold, 0);
    assert_eq!(label(&level, zombieman), StateLabel::Spawn);
}

#[test]
fn monster_bullets_hurt_the_monster_in_their_way() {
    let (mut level, zombieman) = room();
    let imp = level.add_test_monster(point(150., 0.), IMP);
    let player = SightBody { position: point(300., 0.), ..player() };
    level.actor_mut(zombieman).unwrap().target = Some(ActorTarget::Player);
    for _ in 0..20 {
        level.pos_attack(zombieman, Some(player), "DSPISTOL");
    }
    assert!(level.actor(imp).unwrap().health() < 60);
    assert_eq!(target(&level, imp), Some(ActorTarget::Actor(zombieman)));
}

#[test]
fn fireballs_spare_monsters_of_the_shooters_species() {
    const BARON: u16 = 3003;
    const HELL_KNIGHT: u16 = 69;
    // A patch can let them hurt their own species.
    let mut infighting = GameDefinitions::builtin().clone();
    let misc = infighting.misc();
    infighting.replace_misc(MiscDefinition { monsters_infight: true, ..misc });
    let infighting: &GameDefinitions = Box::leak(Box::new(infighting));
    let builtin = GameDefinitions::builtin();
    for (game, shooter_type, ball, victim_type, hurt) in [
        (builtin, IMP, ActorClass::DoomImpBall, IMP, false),
        (builtin, IMP, ActorClass::DoomImpBall, ZOMBIEMAN, true),
        (builtin, BARON, ActorClass::BaronBall, HELL_KNIGHT, false),
        (builtin, HELL_KNIGHT, ActorClass::BaronBall, BARON, false),
        (infighting, HELL_KNIGHT, ActorClass::BaronBall, BARON, true),
    ] {
        let (mut level, _) = room();
        level.set_test_definitions(game);
        // Clear of the room's zombieman at the origin.
        let shooter = level.add_test_monster(point(-200., 100.), shooter_type);
        let victim = level.add_test_monster(point(150., 100.), victim_type);
        let health = level.actor(victim).unwrap().health();
        let player = SightBody { position: point(300., 100.), ..player() };
        level.spawn_missile(shooter, ball, player, Some(player));
        let mut exploded_at = None;
        for _ in 0..70 {
            level.step_actors(None);
            exploded_at = exploded_at.or_else(|| {
                level
                    .actors()
                    .find(|actor| {
                        actor.state().is_some_and(|state| {
                            state.label().unwrap() == StateLabel::Death
                                && !state.definition().flags.shootable
                        })
                    })
                    .map(|fireball| fireball.position().x)
            });
        }
        // The fireball explodes against the victim's front.
        assert!(exploded_at.is_some_and(|x| (100.0..150.0).contains(&x)));
        let victim = level.actor(victim).unwrap();
        assert_eq!(victim.health() < health, hurt);
        assert_eq!(victim.target.is_some(), hurt);
    }
}

#[test]
fn monsters_hurt_by_each_other_fight_back() {
    let (mut level, zombieman) = room();
    let imp = level.add_test_monster(point(300., 0.), IMP);
    level.damage_by_actor(zombieman, 1, imp, None);
    for _ in 0..1050 {
        level.step_actors(None);
    }
    assert!(level.actor(imp).unwrap().health() < 60);
    assert!(level.actor(zombieman).unwrap().health() < 19);
}

#[test]
fn a_killed_zombieman_drops_a_clip_on_the_floor_beneath_it() {
    let (mut level, id) = room();
    let imp = level.add_test_monster(point(100., 0.), 3001);
    level.damage_actor(id, 20, Some(player()));
    level.damage_actor(imp, 60, Some(player()));
    let drops: Vec<_> =
        level.actors().filter(|actor| actor.is_dropped()).collect();
    assert_eq!(drops.len(), 1);
    let clip = drops[0];
    assert_eq!(clip.type_id(), Some(2007));
    assert_eq!((clip.position(), clip.feet_z()), (point(0., 0.), 0.));
    assert!(!clip.is_solid() && !clip.is_shootable());
}

#[test]
fn killed_gunners_drop_their_ammo_or_guns() {
    for (monster, gun) in [(9, 2001), (65, 2002), (84, 2007)] {
        let (mut level, _) = room();
        let id = level.add_test_monster(point(100., 0.), monster);
        level.damage_actor(id, 70, Some(player()));
        let drop = level.actors().find(|actor| actor.is_dropped()).unwrap();
        assert_eq!(drop.type_id(), Some(gun));
    }
}

#[test]
fn some_mbf21_floors_kill_monsters_that_walk() {
    use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
    const CACODEMON: u16 = 3005;
    for (compat, class, dies) in [
        (CompatLevel::Mbf21, ZOMBIEMAN, true),
        (CompatLevel::Mbf21, CACODEMON, false),
        (CompatLevel::Mbf, ZOMBIEMAN, false),
    ] {
        let (mut level, _) = room();
        let profile = CompatibilityProfile::new(GameFamily::Doom, compat);
        level.set_test_profile(profile);
        level.set_test_sector_light(0, 255, 0x2000);
        let id = level.add_test_monster(point(100., 0.), class);
        level.step_actors(None);
        let health = level.actor(id).unwrap().health();
        assert_eq!(health <= 0, dies, "{compat:?} {class}");
    }
}
