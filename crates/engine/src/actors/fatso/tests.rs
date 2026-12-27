use super::FatVolley;
use crate::level::{MapPoint, RuntimeLevel, SightBody};
use redlink_definitions::actors::{ActorClass, StateLabel};

const MANCUBUS: u16 = 67;

fn point(x: f64, y: f64) -> MapPoint {
    MapPoint { x, y }
}

/// The directions of the fat shots of `volley` at a player due east, in
/// degrees.
fn volley_directions(volley: FatVolley) -> Vec<f64> {
    let lines = [
        (point(-512., -512.), point(512., -512.), Some(0), None, 0),
        (point(512., -512.), point(512., 512.), Some(0), None, 0),
        (point(512., 512.), point(-512., 512.), Some(0), None, 0),
        (point(-512., 512.), point(-512., -512.), Some(0), None, 0),
    ];
    let mut level =
        RuntimeLevel::test_level(&[(0., 128.)], &lines, point(0., 0.));
    let id = level.add_test_monster(point(0., 0.), MANCUBUS);
    let player =
        SightBody { position: point(400., 0.), feet_z: 0., height: 56. };
    while level.actor(id).unwrap().state().unwrap().label().unwrap()
        == StateLabel::Spawn
    {
        level.step_actors(Some(player));
    }
    level.fat_attack(id, Some(player), volley);
    let mut directions: Vec<_> = level
        .actors()
        .filter(|actor| {
            actor.state().is_some_and(|state| {
                state.definition().class == ActorClass::FatShot
            })
        })
        .map(|shot| {
            let [x, y, _] = shot.momentum;
            (y.atan2(x).to_degrees() * 1000.).round() / 1000.
        })
        .collect();
    directions.sort_by(f64::total_cmp);
    directions
}

#[test]
fn mancubus_volleys_spread_two_shots_around_the_target() {
    assert_eq!(volley_directions(FatVolley::First), [0., 11.25]);
    assert_eq!(volley_directions(FatVolley::Second), [-22.5, 0.]);
    assert_eq!(volley_directions(FatVolley::Third), [-5.625, 5.625]);
}
