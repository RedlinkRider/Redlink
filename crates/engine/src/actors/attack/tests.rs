use super::hold_fire_chance;
use crate::level::{
    ActorId, ActorTarget, LineCrossing, MapPoint, RuntimeLevel, SightBody,
};
use redlink_definitions::actors::{ActorClass, StateLabel};
use redlink_definitions::{GameDefinitions, StateId};

const ZOMBIEMAN: u16 = 3004;
const IMP: u16 = 3001;
const DEMON: u16 = 3002;
const SPECTRE: u16 = 58;
const CACODEMON: u16 = 3005;
const BARON: u16 = 3003;
const SPIDER_MASTERMIND: u16 = 7;
const HEAVY_WEAPON_DUDE: u16 = 65;
const ARACHNOTRON: u16 = 68;
const REVENANT: u16 = 66;

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

/// An open room with a monster of `type_id` at the origin and, when `wall`
/// is set, a one-sided line across `x = 128`.
fn room(type_id: u16, wall: bool) -> (RuntimeLevel, ActorId) {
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
    let id = level.add_test_monster(point(0., 0.), type_id);
    (level, id)
}

fn player_at(x: f64) -> SightBody {
    SightBody { position: point(x, 0.), feet_z: 0., height: 56. }
}

fn label(level: &RuntimeLevel, id: ActorId) -> StateLabel {
    level.actor(id).unwrap().state().unwrap().label().unwrap()
}

#[test]
fn a_zombieman_shoots_the_player_in_sight_for_3_to_15_damage() {
    let (mut level, id) = room(ZOMBIEMAN, false);
    let player = player_at(300.);
    let mut woke = None;
    let mut first_attack = None;
    let mut hits = Vec::new();
    for tic in 0..1050 {
        level.step_actors(Some(player));
        hits.extend(level.take_player_damage());
        match label(&level, id) {
            StateLabel::See => _ = woke.get_or_insert(tic),
            StateLabel::Missile => _ = first_attack.get_or_insert(tic),
            _ => {}
        }
    }
    assert!(!hits.is_empty());
    assert!(hits.iter().all(|&hit| (3..=15).contains(&hit) && hit % 3 == 0));
    // Eight chases of 4 tics count the reaction time down first.
    assert!(first_attack.unwrap() >= woke.unwrap() + 7 * 4);
}

#[test]
fn walls_stop_bullets() {
    for (wall, hit) in [(true, false), (false, true)] {
        let (mut level, id) = room(ZOMBIEMAN, wall);
        level.fire_bullet(id, 0., 0., 9, Some(player_at(300.)));
        assert_eq!(level.take_player_damage() == [9], hit);
    }
}

#[test]
fn shots_aim_from_above_the_middle_at_the_targets_middle() {
    let (level, id) = room(ZOMBIEMAN, false);
    // The zombieman shoots from 56 / 2 + 8 = 36 units up.
    for (feet_z, middle) in [(0., 28.), (64., 92.)] {
        let target = SightBody { feet_z, ..player_at(300.) };
        let slope = level.aim_slope(id, target);
        assert!((slope - (middle - 36.) / 300.).abs() < 1e-9, "{slope}");
    }
}

#[test]
fn an_imp_next_to_the_player_attacks_in_melee() {
    let (mut level, id) = room(IMP, false);
    let melee = (0..200).any(|_| {
        level.step_actors(Some(player_at(40.)));
        label(&level, id) == StateLabel::Melee
    });
    assert!(melee);
}

#[test]
fn a_demon_bites_the_player_next_to_it_for_4_to_40_damage() {
    let (mut level, _) = room(DEMON, false);
    let mut hits = Vec::new();
    for _ in 0..350 {
        level.step_actors(Some(player_at(40.)));
        hits.extend(level.take_player_damage());
    }
    assert!(!hits.is_empty());
    assert!(hits.iter().all(|&hit| (4..=40).contains(&hit) && hit % 4 == 0));
}

#[test]
fn a_demon_out_of_reach_does_not_bite() {
    let (mut level, id) = room(DEMON, false);
    let far = player_at(400.);
    let woke = (0..200).any(|_| {
        level.step_actors(Some(far));
        label(&level, id) == StateLabel::See
    });
    assert!(woke);
    level.sarg_attack(id, Some(far));
    assert!(level.take_player_damage().is_empty());
}

#[test]
fn cacodemons_and_barons_strike_in_reach_and_throw_balls_from_afar() {
    type Attack = fn(&mut RuntimeLevel, ActorId, Option<SightBody>);
    let attacks: [(u16, Attack, u16, u16, ActorClass); 2] = [
        (
            CACODEMON,
            RuntimeLevel::head_attack,
            6,
            10,
            ActorClass::CacodemonBall,
        ),
        (BARON, RuntimeLevel::bruis_attack, 8, 10, ActorClass::BaronBall),
    ];
    for (type_id, attack, sides, multiplier, ball) in attacks {
        let (mut level, id) = room(type_id, false);
        let far = player_at(400.);
        let woke = (0..200).any(|_| {
            level.step_actors(Some(far));
            label(&level, id) == StateLabel::See
        });
        assert!(woke);
        let balls = |level: &RuntimeLevel| {
            level
                .actors()
                .filter(|actor| {
                    actor.state().map(|state| state.class()) == Some(ball)
                })
                .count()
        };
        let before = balls(&level);
        attack(&mut level, id, Some(far));
        assert_eq!(balls(&level), before + 1);
        assert!(level.take_player_damage().is_empty());

        attack(&mut level, id, Some(player_at(40.)));
        let hits = level.take_player_damage();
        let &[hit] = hits.as_slice() else { panic!("{hits:?}") };
        assert_eq!(hit % multiplier, 0);
        assert!((1..=sides).contains(&(hit / multiplier)), "{hit}");
    }
}

#[test]
fn a_spider_mastermind_keeps_firing_until_its_target_is_gone() {
    let (mut level, id) = room(SPIDER_MASTERMIND, false);
    let player = player_at(300.);
    let attacked = (0..700).any(|_| {
        level.step_actors(Some(player));
        label(&level, id) == StateLabel::Missile
    });
    assert!(attacked);
    for _ in 0..100 {
        level.refire(id, Some(player), 10);
        assert_eq!(label(&level, id), StateLabel::Missile);
    }
    let stopped = (0..100).any(|_| {
        level.refire(id, None, 10);
        // The first walk frame runs Metal, which immediately checks for a
        // target and returns the spider to Spawn when there is none.
        label(&level, id) == StateLabel::Spawn
    });
    assert!(stopped);
}

#[test]
fn a_heavy_weapon_dude_fires_bursts_until_its_target_is_gone() {
    let (mut level, id) = room(HEAVY_WEAPON_DUDE, false);
    let player = player_at(300.);
    let mut hits = Vec::new();
    let mut burst = 0;
    for _ in 0..1050 {
        level.step_actors(Some(player));
        hits.extend(level.take_player_damage());
        if label(&level, id) == StateLabel::Missile {
            burst += 1;
        } else if burst < 30 {
            burst = 0;
        }
    }
    assert!(burst >= 30, "no burst longer than one round");
    assert!(hits.iter().all(|&hit| (3..=15).contains(&hit) && hit % 3 == 0));
    let stopped = (0..100).any(|_| {
        level.refire(id, None, 40);
        label(&level, id) != StateLabel::Missile
    });
    assert!(stopped);
}

#[test]
fn an_arachnotron_fires_plasma_bursts_for_5_to_40_damage() {
    let (mut level, id) = room(ARACHNOTRON, false);
    let player = player_at(300.);
    let mut hits = Vec::new();
    for _ in 0..1050 {
        level.step_actors(Some(player));
        hits.extend(level.take_player_damage());
    }
    assert_eq!(label(&level, id), StateLabel::Missile);
    assert!(hits.len() > 10);
    assert!(hits.iter().all(|&hit| (5..=40).contains(&hit) && hit % 5 == 0));
}

/// The chance that a monster of `class` holds its fire at `distance`.
fn chance_of(class: ActorClass, distance: f64) -> Option<f64> {
    let monster = GameDefinitions::builtin().actor(class);
    let has_melee = monster.states.melee != StateId::NULL;
    hold_fire_chance(distance, has_melee, monster.flags.mbf21)
}

#[test]
fn far_targets_lower_missile_chances_up_to_each_class_cap() {
    assert_eq!(chance_of(ActorClass::ZombieMan, 300.), Some(108.));
    assert_eq!(chance_of(ActorClass::ZombieMan, 1000.), Some(200.));
    assert_eq!(chance_of(ActorClass::DoomImp, 200.), Some(136.));
    assert_eq!(chance_of(ActorClass::Cyberdemon, 300.), Some(54.));
    assert_eq!(chance_of(ActorClass::Cyberdemon, 1000.), Some(160.));
    assert_eq!(chance_of(ActorClass::LostSoul, 400.), Some(104.));
}

#[test]
fn revenants_hold_their_missile_within_196_units_past_melee_range() {
    let chance = |distance| chance_of(ActorClass::Revenant, distance);
    assert_eq!(chance(259.), None);
    assert_eq!(chance(260.), Some(98.));
    assert_eq!(chance(1000.), Some(200.));
}

#[test]
fn archviles_hold_their_missile_beyond_896_units_past_their_bias() {
    let chance = |distance| chance_of(ActorClass::Archvile, distance);
    assert_eq!(chance(1088.), Some(200.));
    assert_eq!(chance(1089.), None);
}

#[test]
fn a_revenant_punches_the_player_next_to_it_for_6_to_60_damage() {
    let (mut level, _) = room(REVENANT, false);
    let mut hits = Vec::new();
    for _ in 0..350 {
        level.step_actors(Some(player_at(40.)));
        hits.extend(level.take_player_damage());
    }
    assert!(!hits.is_empty());
    assert!(hits.iter().all(|&hit| (6..=60).contains(&hit) && hit % 6 == 0));
}

#[test]
fn monster_bullets_queue_the_special_lines_they_reach_for_gun_activation() {
    const WALL: usize = 4;
    const SHOOT_OPEN_DOOR: i32 = 46;
    let (mut level, id) = room(ZOMBIEMAN, true);
    level.set_test_line_special(WALL, SHOOT_OPEN_DOOR);
    level.actor_mut(id).unwrap().target =
        Some(crate::level::ActorTarget::Player);
    for _ in 0..10 {
        level.pos_attack(id, Some(player_at(300.)), "DSPISTOL");
    }
    // The wall faces away from the monster.
    let hit = LineCrossing { line: WALL, from_front: false };
    assert_eq!(level.take_monster_shot_lines(), [hit; 10]);
    assert!(level.take_shot_lines().is_empty());
    assert!(level.take_player_damage().is_empty());
}

#[test]
fn monsters_aim_up_to_45_degrees_off_against_a_shadow() {
    let angles = |target: Option<u16>, player_shadow: bool| -> Vec<f64> {
        (0..16)
            .map(|draws| {
                let (mut level, id) = room(ZOMBIEMAN, false);
                level.set_player_shadow(player_shadow);
                let target = target.map_or(ActorTarget::Player, |type_id| {
                    let other =
                        level.add_test_monster(point(200., 0.), type_id);
                    ActorTarget::Actor(other)
                });
                level.actor_mut(id).unwrap().target = Some(target);
                for _ in 0..draws {
                    level.random_mut().byte();
                }
                let (_, angle) =
                    level.face_target(id, Some(player_at(200.))).unwrap();
                if angle > 180. { angle - 360. } else { angle }
            })
            .collect()
    };
    assert!(angles(Some(DEMON), false).iter().all(|&angle| angle == 0.));
    assert!(angles(None, false).iter().all(|&angle| angle == 0.));
    for shadow in [angles(Some(SPECTRE), false), angles(None, true)] {
        assert!(shadow.iter().any(|&angle| angle != 0.));
        assert!(shadow.iter().all(|&angle| angle.abs() <= 45.), "{shadow:?}");
    }
}
