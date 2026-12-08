use super::{
    ActorAction, ProjectileKind, Sequence, SequenceEnd, doom::doom_actor,
};

const DOOM_MONSTERS: [u16; 3] = [3004, 9, 3001];

fn sequences(editor_number: u16) -> Vec<Sequence> {
    let Some(actor) = doom_actor(editor_number) else {
        return Vec::new();
    };
    let s = actor.sequences;
    [
        Some(s.idle),
        Some(s.chase),
        s.melee,
        s.ranged,
        s.pain,
        Some(s.death),
        s.gib,
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn assert_well_formed(sequence: Sequence) {
    let frames: usize =
        sequence.strips.iter().map(|strip| strip.frames.len()).sum();
    assert!(frames > 0);
    for strip in sequence.strips {
        assert_eq!(strip.sprite.len(), 4);
        assert!(strip.sprite.bytes().all(|b| b.is_ascii_alphanumeric()));
        assert!(!strip.frames.is_empty());
        assert!(strip.frames.bytes().all(|b| b.is_ascii_uppercase()));
    }
    if let SequenceEnd::Loop(index) = sequence.end {
        assert!(usize::from(index) < frames);
    }
}

#[test]
fn every_doom_monster_is_defined_once() {
    for editor_number in DOOM_MONSTERS {
        assert_eq!(
            doom_actor(editor_number).map(|actor| actor.editor_number),
            Some(editor_number)
        );
    }
    assert!(doom_actor(1).is_none());
}

#[test]
fn every_sequence_is_well_formed() {
    for editor_number in DOOM_MONSTERS {
        let all = sequences(editor_number);
        assert!(all.len() >= 3, "editor number {editor_number}");
        all.into_iter().for_each(assert_well_formed);
    }
    for kind in [
        ProjectileKind::ImpFireball,
        ProjectileKind::CacodemonBall,
        ProjectileKind::BaronBall,
        ProjectileKind::Rocket,
    ] {
        assert_well_formed(kind.definition().flight);
        assert_well_formed(kind.definition().burst);
    }
}

#[test]
fn monsters_wake_from_idle_and_attack_or_chase() {
    for editor_number in DOOM_MONSTERS {
        let Some(actor) = doom_actor(editor_number) else {
            panic!("missing {editor_number}");
        };
        let first = actor.sequences.idle.strips.first().and_then(|s| s.action);
        assert_eq!(first, Some(ActorAction::Look));
        assert!(
            actor.sequences.melee.is_some() || actor.sequences.ranged.is_some()
        );
    }
}
