use super::*;
use crate::level::ActorId;

const ZOMBIEMAN: u16 = 3004;
const TWO_SIDED: u32 = 0x0004;
const SECRET: u32 = 0x0020;
/// Leaves sight through the door but no room for a monster to pass.
const NARROW_DOOR: f64 = 40.;

/// A zombieman in room A that sees the player in room B through a door
/// opened too narrowly to pass, with the door's west line flagged `flags`.
fn monster_behind_door(
    special: i32,
    flags: u32,
) -> (RuntimeLevel, PlayerBody, ActorId) {
    let mut level = corridor(NARROW_DOOR, p(100., 0.), &[]);
    level.set_test_line_special(WEST_DOOR_LINE, special);
    level.set_test_line_flags(WEST_DOOR_LINE, TWO_SIDED | flags);
    level.set_test_line_flags(EAST_DOOR_LINE, TWO_SIDED);
    let body = PlayerBody::spawn(&level).unwrap();
    let id = level.add_test_monster(p(-64., 0.), ZOMBIEMAN);
    (level, body, id)
}

fn monster_x(level: &RuntimeLevel, id: ActorId) -> f64 {
    level.actor(id).unwrap().position().x
}

#[test]
fn a_chasing_monster_opens_a_manual_door_and_walks_through() {
    let (mut level, mut body, id) = monster_behind_door(1, 0);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    let mut furthest = monster_x(&level, id);
    for _ in 0..140 {
        run_steps(&mut movers, &mut level, Some(&mut body), 1);
        furthest = furthest.max(monster_x(&level, id));
    }
    assert!(door_ceiling(&level) > NARROW_DOOR);
    assert!(furthest > 16., "{furthest}");
}

#[test]
fn monsters_do_not_open_secret_or_locked_doors() {
    for (special, flags) in [(1, SECRET), (32, 0)] {
        let (mut level, mut body, id) = monster_behind_door(special, flags);
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        run_steps(&mut movers, &mut level, Some(&mut body), 210);
        assert_eq!(door_ceiling(&level), NARROW_DOOR);
        assert!(monster_x(&level, id) < 0.);
    }
}

#[test]
fn a_monster_reopens_a_closing_door_but_never_closes_one() {
    let (mut level, _, _) = monster_behind_door(1, 0);
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    let sector = door_sector(&level);
    movers.doors.insert(
        sector,
        Door::start(&level, sector, door_action(&level)).unwrap(),
    );
    movers.doors.get_mut(&sector).unwrap().phase = DoorPhase::Closing;
    movers.open_door_for_monster(&level, WEST_DOOR_LINE);
    assert_eq!(movers.door_phase(sector), Some(DoorPhase::Opening));
    movers.doors.get_mut(&sector).unwrap().phase =
        DoorPhase::Waiting { remaining_steps: 10 };
    movers.open_door_for_monster(&level, WEST_DOOR_LINE);
    assert_eq!(
        movers.door_phase(sector),
        Some(DoorPhase::Waiting { remaining_steps: 10 })
    );
}

fn door_action(level: &RuntimeLevel) -> DoorAction {
    match level.line(WEST_DOOR_LINE).unwrap().special.action {
        LineAction::Door(action) => action,
        _ => unreachable!(),
    }
}

#[test]
fn monsters_stall_at_locked_manual_doors_they_may_use() {
    let sideways = |special| {
        let (mut level, mut body, id) = monster_behind_door(special, 0);
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        let mut widest: f64 = 0.;
        for _ in 0..210 {
            run_steps(&mut movers, &mut level, Some(&mut body), 1);
            widest = widest.max(level.actor(id).unwrap().position().y.abs());
        }
        assert_eq!(door_ceiling(&level), NARROW_DOOR);
        widest
    };
    assert_eq!(sideways(32), 0.);
    assert!(sideways(26) > 0.);
}

#[test]
fn monsters_trigger_only_the_walk_over_lines_classic_doom_allows_them() {
    const TRIGGER_LINE: usize = 10;
    for (special, opens) in [(4, true), (2, false)] {
        let trigger =
            (p(-32., -32.), p(-32., 32.), Some(ROOM_A), Some(ROOM_A), 0);
        let mut level = corridor(NARROW_DOOR, p(100., 0.), &[trigger]);
        level.set_test_line_special(WEST_DOOR_LINE, 0);
        level.set_test_line_flags(WEST_DOOR_LINE, TWO_SIDED);
        level.set_test_line_flags(EAST_DOOR_LINE, TWO_SIDED);
        level.set_test_line_flags(TRIGGER_LINE, TWO_SIDED);
        level.set_test_line_special(TRIGGER_LINE, special);
        level.set_test_line_tag(TRIGGER_LINE, 1);
        level.set_test_sector_tag(DOOR, 1);
        let mut body = PlayerBody::spawn(&level).unwrap();
        let id = level.add_test_monster(p(-64., 0.), ZOMBIEMAN);
        let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
        // The chase turns at random, so track the farthest east reached.
        let mut eastmost = f64::MIN;
        for _ in 0..140 {
            run_steps(&mut movers, &mut level, Some(&mut body), 1);
            eastmost = eastmost.max(monster_x(&level, id));
        }
        assert!(eastmost > -32., "special {special}");
        assert_eq!(door_ceiling(&level) > NARROW_DOOR, opens, "{special}");
    }
}
