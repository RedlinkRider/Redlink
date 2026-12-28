use crate::SimulationRate;
use crate::compat::{CompatLevel, CompatibilityProfile, GameFamily};
use crate::level::{ActorId, MapPoint, RuntimeLevel, SkillLevel, TWO_SIDED};
use crate::movers::SectorMovers;
use crate::player::PlayerBody;
use crate::specials::ExitKind;
use redlink_definitions::{GameMessage, actors::StateLabel};

const PLAYER_ONE: u16 = 1;
const PLAYER_TWO: u16 = 2;
const ZOMBIEMAN: u16 = 3004;
const BLOCKS_MONSTERS: u32 = 2;
const BLOCKS_PLAYERS: u32 = 0x2000;
/// A two-sided line across the way east, whose front faces west.
const LINE: usize = 4;
const DOLL_START: MapPoint = MapPoint { x: 100.0, y: 0.0 };
const PLAYER_START: MapPoint = MapPoint { x: 0.0, y: -400.0 };
const DESTINATION: MapPoint = MapPoint { x: -300.0, y: 300.0 };

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

/// An open room with a two-sided line across `x = 128`, a doll's start just
/// west of it and the player's own start, in a new game.
fn room() -> (RuntimeLevel, ActorId) {
    let level = room_with_line_to(512.);
    let id = doll_ids(&level)[0];
    (level, id)
}

/// The [`room`] with the line across it only from its south wall to
/// `y = north_end`.
fn room_with_line_to(north_end: f64) -> RuntimeLevel {
    let mut level = RuntimeLevel::test_level(
        &[(0.0, 128.0)],
        &[
            (point(-512., -512.), point(512., -512.), Some(0), None, 0),
            (point(512., -512.), point(512., 512.), Some(0), None, 0),
            (point(512., 512.), point(-512., 512.), Some(0), None, 0),
            (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
            (point(128., north_end), point(128., -512.), Some(0), Some(0), 0),
        ],
        PLAYER_START,
    );
    level.add_test_thing(DOLL_START, 0.0, PLAYER_ONE, 0);
    level.add_test_thing(PLAYER_START, 0.0, PLAYER_ONE, 0);
    level.start_test_doom_game(SkillLevel::Medium);
    level.set_test_line_flags(LINE, TWO_SIDED);
    level.set_test_sector_tag(0, 1);
    level.set_test_line_tag(LINE, 1);
    level
}

fn doll_ids(level: &RuntimeLevel) -> Vec<ActorId> {
    level
        .actors()
        .filter(|actor| actor.is_voodoo_doll())
        .map(|actor| actor.id())
        .collect()
}

/// Pushes the doll and runs one world tic. Returns the exit it caused.
fn push(
    level: &mut RuntimeLevel,
    movers: &mut SectorMovers,
    body: &mut PlayerBody,
    id: ActorId,
    (east, north): (f64, f64),
) -> Option<ExitKind> {
    level.actor_mut(id).unwrap().momentum = [east, north, 0.0];
    movers.tic(level, Some(body));
    movers.take_exit_request()
}

fn game() -> (RuntimeLevel, ActorId, SectorMovers, PlayerBody) {
    let (mut level, id) = room();
    let movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    let body = PlayerBody::spawn(&level).unwrap();
    (level, id, movers, body)
}

fn position(level: &RuntimeLevel, id: ActorId) -> MapPoint {
    level.actor(id).unwrap().position()
}

#[test]
fn every_earlier_start_of_the_player_leaves_a_doll_at_any_skill() {
    let (mut level, id) = room();
    level.add_test_thing(point(200., 200.), 0.0, PLAYER_TWO, 0);
    level.set_monsters_enabled(false);
    for skill in [SkillLevel::Baby, SkillLevel::Nightmare] {
        level.start_test_doom_game(skill);
        let dolls = doll_ids(&level);
        assert_eq!(dolls.len(), 1);
        assert_eq!(position(&level, dolls[0]), DOLL_START);
    }
    assert!(level.actor(id).is_none(), "a new game replaces the dolls");
    assert_eq!(level.kill_totals(), (0, 0));
    assert_eq!(level.random_draws(), 0, "a doll draws no random number");
}

#[test]
fn a_doll_crosses_lines_only_the_player_may_cross() {
    let (mut level, id, mut movers, mut body) = game();
    level.set_test_line_special(LINE, 52);
    let exit = push(&mut level, &mut movers, &mut body, id, (30., 0.));
    assert_eq!(exit, Some(ExitKind::Normal));
}

#[test]
fn a_doll_crosses_the_lines_its_box_touches_beside_its_middle() {
    // The line ends beside the doll's way, nearer than its radius of 16 or not.
    for (north_end, crossed) in [(-8.0, true), (-16.0, false)] {
        let mut level = room_with_line_to(north_end);
        level.set_test_line_special(LINE, 52);
        let id = doll_ids(&level)[0];
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        let mut body = PlayerBody::spawn(&level).unwrap();
        // Touching it is not enough while the middle stays on its side.
        let exit = push(&mut level, &mut movers, &mut body, id, (20., 0.));
        assert_eq!(exit, None);
        let exit = push(&mut level, &mut movers, &mut body, id, (15., 0.));
        assert_eq!(exit, crossed.then_some(ExitKind::Normal), "{north_end}");
    }
}

#[test]
fn a_monster_does_not_cross_lines_for_the_player() {
    let (mut level, _, mut movers, mut body) = game();
    level.set_test_line_special(LINE, 52);
    let id = level.add_test_monster(point(110., 200.), ZOMBIEMAN);
    let exit = push(&mut level, &mut movers, &mut body, id, (30., 0.));
    assert_eq!(exit, None);
}

#[test]
fn lines_that_block_monsters_let_a_doll_through() {
    let (mut level, id, mut movers, mut body) = game();
    level.set_test_line_flags(LINE, TWO_SIDED | BLOCKS_MONSTERS);
    push(&mut level, &mut movers, &mut body, id, (30., 0.));
    assert_eq!(position(&level, id), point(130., 0.));
}

#[test]
fn lines_that_block_players_stop_a_doll() {
    let (mut level, id, mut movers, mut body) = game();
    level.set_test_line_flags(LINE, TWO_SIDED | BLOCKS_PLAYERS);
    push(&mut level, &mut movers, &mut body, id, (30., 0.));
    assert!(position(&level, id).x < 130.);
}

#[test]
fn a_blocked_doll_slides_along_the_wall() {
    let (mut level, id, mut movers, mut body) = game();
    level.set_actor_pose(id, point(490., 0.), 0.0);
    push(&mut level, &mut movers, &mut body, id, (10., 10.));
    assert_eq!(position(&level, id), point(490., 10.));
    let [east, north, _] = level.actor(id).unwrap().momentum;
    assert_eq!(east, 0.0);
    assert!(north > 0.0);
}

#[test]
fn a_doll_goes_on_pushing_against_a_body_until_it_is_gone() {
    let (mut level, id, mut movers, mut body) = game();
    let monster = level.add_test_monster(point(140., 0.), ZOMBIEMAN);
    level.set_actor_pose(id, DOLL_START, 8.0);
    push(&mut level, &mut movers, &mut body, id, (5., 0.));
    assert_eq!(position(&level, id), DOLL_START);
    assert_eq!(level.actor(id).unwrap().momentum[0], 5.0);
    level.remove_actor(monster);
    movers.tic(&mut level, Some(&mut body));
    assert_eq!(position(&level, id), point(105., 0.));
}

#[test]
fn a_doll_never_lands_on_the_lowest_floor_there_is() {
    for (floor, glides) in [(-32768.0, true), (-32000.0, false)] {
        let (mut level, id, mut movers, mut body) = game();
        level.set_test_planes(0, (floor, floor + 57.0));
        level.set_actor_pose(id, DOLL_START, floor + 1.0);
        push(&mut level, &mut movers, &mut body, id, (1., 0.));
        for _ in 0..99 {
            movers.tic(&mut level, Some(&mut body));
        }
        let push = level.actor(id).unwrap().momentum[0];
        assert_eq!(push, if glides { 1.0 } else { 0.0 }, "{floor}");
    }
}

#[test]
fn a_teleported_doll_kills_what_stands_in_its_way() {
    let (mut level, id, mut movers, mut body) = game();
    level.set_test_line_special(LINE, 39);
    level.set_test_teleport_destination(DESTINATION, 90);
    let monster = level.add_test_monster(DESTINATION, ZOMBIEMAN);
    push(&mut level, &mut movers, &mut body, id, (30., 0.));
    assert_eq!(position(&level, id), DESTINATION);
    assert!(!level.actor(monster).unwrap().is_alive());
}

#[test]
fn a_doll_teleported_onto_the_player_kills_the_player() {
    let (mut level, id, mut movers, mut body) = game();
    level.set_test_line_special(LINE, 39);
    level.set_test_teleport_destination(PLAYER_START, 90);
    push(&mut level, &mut movers, &mut body, id, (30., 0.));
    assert_eq!(position(&level, id), PLAYER_START);
    assert!(!body.is_alive());
}

/// Hits the doll for `damage` and runs one world tic.
fn hit(
    level: &mut RuntimeLevel,
    movers: &mut SectorMovers,
    body: &mut PlayerBody,
    id: ActorId,
    damage: u16,
) {
    level.damage_actor(id, damage, None);
    movers.tic(level, Some(body));
}

fn shows(level: &RuntimeLevel, id: ActorId) -> StateLabel {
    level.actor(id).unwrap().state().unwrap().label().unwrap()
}

#[test]
fn the_player_takes_the_damage_done_to_a_doll() {
    let (mut level, id, mut movers, mut body) = game();
    hit(&mut level, &mut movers, &mut body, id, 30);
    assert_eq!(body.inventory().health(), 70);
    assert!(level.actor(id).unwrap().is_shootable());
    assert_eq!(shows(&level, id), StateLabel::Pain);
    assert_eq!(body.position(), PLAYER_START, "only the doll is pushed");
}

#[test]
fn the_easiest_skill_halves_the_damage_done_to_a_doll_once() {
    let (mut level, id, mut movers, mut body) = game();
    level.set_test_skill(SkillLevel::Baby);
    hit(&mut level, &mut movers, &mut body, id, 30);
    assert_eq!(body.inventory().health(), 85);
}

#[test]
fn a_hit_that_kills_the_player_kills_the_doll_it_struck() {
    let (mut level, id, mut movers, mut body) = game();
    hit(&mut level, &mut movers, &mut body, id, 30);
    hit(&mut level, &mut movers, &mut body, id, 80);
    assert!(!body.is_alive());
    assert_eq!(shows(&level, id), StateLabel::Death);
    assert_eq!(level.kill_totals(), (0, 0));
}

#[test]
fn a_shot_pushes_the_doll_and_not_the_player() {
    let (mut level, id, mut movers, mut body) = game();
    level.damage_actor(id, 20, Some(body.sight_body()));
    let [_, north, _] = level.actor(id).unwrap().momentum;
    assert!(north > 0.0);
    movers.tic(&mut level, Some(&mut body));
    assert_eq!(body.position(), PLAYER_START);
}

#[test]
fn a_doll_that_moves_over_an_item_gives_it_to_the_player() {
    const SHELLS: u16 = 2008;
    let (mut level, id, _, mut body) = game();
    level.add_test_thing(DOLL_START, 0.0, SHELLS, 0);
    assert!(body.collect_through_dolls(&mut level).is_empty(), "at rest");

    level.actor_mut(id).unwrap().momentum = [4.0, 0.0, 0.0];
    level.step_actors(None);
    let messages = body.collect_through_dolls(&mut level);
    assert_eq!(messages, [GameMessage::Shells]);
}

#[test]
fn a_doll_on_ice_bounces_off_a_wall_like_the_player() {
    let (mut level, id, mut movers, mut body) = game();
    level.set_test_friction(150.);
    level.set_actor_pose(id, point(490., 0.), 0.0);
    push(&mut level, &mut movers, &mut body, id, (10., 4.));
    let [east, north, _] = level.actor(id).unwrap().momentum;
    let kept = 62463. / 65536.;
    assert_eq!([east, north], [-5. * kept, 2. * kept]);
    let grunt = |sound: &crate::SoundEvent| {
        sound.origin == crate::SoundOrigin::Actor(id)
            && sound.effect == redlink_definitions::SoundEffect::Grunt
    };
    assert!(level.take_sound_events().any(|sound| grunt(&sound)));
}

#[test]
fn a_slow_conveyor_carries_a_doll_at_its_full_speed_in_mbf21() {
    for (rules, moves_on) in
        [(CompatLevel::Mbf, false), (CompatLevel::Mbf21, true)]
    {
        let (mut level, id, ..) = game();
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            rules,
        ));
        let doll = level.actor_mut(id).unwrap();
        doll.momentum = [0.05, 0., 0.];
        doll.carried = true;
        level.move_horizontally(id, None);
        let kept = level.actor(id).unwrap().momentum[0] > 0.;
        assert_eq!(kept, moves_on, "{rules:?}");
    }
}
