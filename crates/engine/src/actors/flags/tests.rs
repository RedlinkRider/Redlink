use super::super::state_arguments::tests::{acting_with, run};
use redlink_definitions::actors::{ActionFunction, Mbf21Flag};

const SHOOTABLE: i32 = 0x4;
const AMBUSH: i32 = 0x20;
const NO_GRAVITY: i32 = 0x200;
const CORPSE: i32 = 0x10_0000;

#[test]
fn a_state_sets_and_clears_flags_of_its_actor_alone() {
    let words = [NO_GRAVITY | AMBUSH | CORPSE, 0x2_0000];
    let (mut level, id) = acting_with(ActionFunction::AddFlags, &words);
    run(&mut level, id, None);
    let actor = level.actor(id).unwrap();
    assert!(actor.flags().no_gravity && actor.ambush && actor.is_alive());
    assert!(actor.flags().solid && actor.flags().shootable);
    assert!(actor.flags().mbf21.has(Mbf21Flag::Rip));
    assert!(!actor.state().unwrap().definition().flags.no_gravity);

    let (mut level, id) =
        acting_with(ActionFunction::RemoveFlags, &[SHOOTABLE]);
    run(&mut level, id, None);
    let actor = level.actor(id).unwrap();
    assert!(!actor.is_shootable() && actor.flags().solid);
}
