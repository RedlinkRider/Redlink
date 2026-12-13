use super::super::super::{MapPoint, RuntimeLevel};
use super::super::ActorId;
use redlink_definitions::actors::StateLabel;

const ZOMBIEMAN: u16 = 3004;

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

/// An open room with a zombieman at the origin.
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

/// Lowers the room's ceiling to `height` and crushes what no longer fits.
fn lower_ceiling(level: &mut RuntimeLevel, height: f64) {
    let sector = level.sector_id(0).unwrap();
    level.sector_mut(sector).unwrap().ceiling_height = height;
    level.crush_corpses(&[sector]);
}

fn kill(level: &mut RuntimeLevel, id: ActorId) {
    level.damage_actor(id, 1000, None);
    for _ in 0..70 {
        level.step_actors(None);
    }
}

#[test]
fn a_corpse_that_no_longer_fits_becomes_gibs() {
    let (mut level, id) = room();
    kill(&mut level, id);
    // A zombieman's corpse is 14 units tall.
    lower_ceiling(&mut level, 10.);
    let gibs = level.actor(id).unwrap();
    let state = gibs.state().unwrap();
    assert_eq!(state.label(), StateLabel::Crush);
    assert_eq!(state.sprite_frame(), Some(("POL5", 'A')));
    assert_eq!(state.tics(), -1);
    assert_eq!((gibs.radius(), gibs.height()), (0., 0.));
    assert!(!gibs.is_solid());
    assert_eq!(level.kill_totals(), (1, 1));
}

#[test]
fn corpses_that_fit_and_the_living_are_not_gibbed() {
    let (mut level, id) = room();
    kill(&mut level, id);
    lower_ceiling(&mut level, 20.);
    assert_ne!(
        level.actor(id).unwrap().state().unwrap().label(),
        StateLabel::Crush
    );

    let (mut level, id) = room();
    lower_ceiling(&mut level, 40.);
    assert!(level.actor(id).unwrap().is_alive());
}

#[test]
fn crushing_removes_items_monsters_dropped() {
    let (mut level, id) = room();
    kill(&mut level, id);
    let dropped = |level: &RuntimeLevel| {
        level.actors().filter(|actor| actor.dropped).count()
    };
    assert_eq!(dropped(&level), 1);
    lower_ceiling(&mut level, 8.);
    assert_eq!(dropped(&level), 0);
}

#[test]
fn a_corpse_that_only_reaches_into_the_sector_is_crushed_too() {
    let wall = |from, to| (from, to, Some(0), Some(1), 0);
    let lines = [
        wall(point(0., 100.), point(0., -100.)),
        (point(-512., -100.), point(-512., 100.), Some(0), None, 0),
    ];
    let mut level = RuntimeLevel::test_level(
        &[(0., 128.), (0., 128.)],
        &lines,
        point(-300., 0.),
    );
    let edge = level.add_test_monster(point(-10., 0.), ZOMBIEMAN);
    let clear = level.add_test_monster(point(-100., 0.), ZOMBIEMAN);
    kill(&mut level, edge);
    kill(&mut level, clear);
    let sector = level.sector_id(1).unwrap();
    level.sector_mut(sector).unwrap().ceiling_height = 4.;
    level.crush_corpses(&[sector]);
    let label = |id| level.actor(id).unwrap().state().unwrap().label();
    assert_eq!(label(edge), StateLabel::Crush);
    assert_ne!(label(clear), StateLabel::Crush);
}
