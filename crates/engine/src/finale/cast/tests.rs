use redlink_definitions::actors::StateLabel;

use redlink_definitions::{GameDefinitions, GameMission};

use super::CastCall;

fn label(cast: &CastCall) -> StateLabel {
    cast.state.label().unwrap()
}

fn run_tics(cast: &mut CastCall, tics: i32) {
    for _ in 0..tics {
        cast.tic();
    }
}

#[test]
fn a_member_walks_twelve_states_then_attacks_and_walks_again() {
    let mut cast =
        CastCall::new(GameDefinitions::builtin(), GameMission::DoomII)
            .unwrap_or_else(|| unreachable!());
    assert_eq!(cast.name(), "ZOMBIEMAN");
    // The zombieman's walk states last 4 tics each.
    run_tics(&mut cast, 12 * 4 - 1);
    assert_eq!(label(&cast), StateLabel::See);
    run_tics(&mut cast, 1);
    assert_eq!(label(&cast), StateLabel::Missile);
    // Its attack lasts 10, 8 and 8 tics before it walks again.
    for _ in 0..9 {
        assert_eq!(cast.tic().1, None);
    }
    assert_eq!(cast.tic().1, Some(redlink_definitions::SoundEffect::Pistol));
    run_tics(&mut cast, 16);
    assert_eq!(label(&cast), StateLabel::See);
    assert!(!cast.attacking);
}

#[test]
fn a_killed_member_dies_once_then_the_next_walks_on() {
    let mut cast =
        CastCall::new(GameDefinitions::builtin(), GameMission::DoomII)
            .unwrap_or_else(|| unreachable!());
    assert_eq!(
        cast.kill(),
        Some(redlink_definitions::SoundEffect::Monster("DSPODTH1"))
    );
    assert_eq!(cast.kill(), None);
    assert_eq!(label(&cast), StateLabel::Death);
    // The zombieman falls in 4 states of 5 tics, then lies for 15.
    run_tics(&mut cast, 4 * 5 + 15 - 1);
    assert_eq!(cast.name(), "ZOMBIEMAN");
    run_tics(&mut cast, 1);
    assert_eq!(cast.name(), "SHOTGUN GUY");
    assert_eq!(label(&cast), StateLabel::See);
    assert_eq!(
        cast.kill(),
        Some(redlink_definitions::SoundEffect::Monster("DSPODTH2"))
    );
}

#[test]
fn a_new_cast_member_plays_its_sight_sound() {
    let mut cast =
        CastCall::new(GameDefinitions::builtin(), GameMission::DoomII)
            .unwrap_or_else(|| unreachable!());
    cast.kill();
    let sound = (0..100).find_map(|_| cast.tic().1);
    assert_eq!(cast.name(), "SHOTGUN GUY");
    assert_eq!(
        sound,
        Some(redlink_definitions::SoundEffect::Monster("DSPOSIT2"))
    );
}
