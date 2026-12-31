use std::collections::BTreeSet;

use redlink_definitions::{
    InterlevelAnimation, InterlevelCondition as Condition,
    InterlevelDefinition, InterlevelDuration as Duration, InterlevelFrame,
    InterlevelLayer, LumpName,
};

use super::{InterlevelFacts, InterlevelPage};

fn name(name: &str) -> LumpName {
    LumpName::parse(name).unwrap()
}

/// A page with one animation of these frames: `F0`, `F1` and so on.
fn page(frames: &[(Duration, bool)], conditions: Vec<Condition>) -> Page {
    let frames = frames.iter().enumerate();
    let frames = frames.map(|(index, &(duration, random_start))| {
        let picture = name(&format!("F{index}"));
        InterlevelFrame { picture, duration, random_start }
    });
    let animation = InterlevelAnimation {
        position: [1, 2],
        frames: frames.collect(),
        conditions,
    };
    Page(InterlevelDefinition {
        background: name("BACK"),
        music: name("SONG"),
        layers: vec![InterlevelLayer {
            animations: vec![animation],
            conditions: Vec::new(),
        }],
    })
}

struct Page(InterlevelDefinition);

impl Page {
    fn start(&self, seed: u64) -> InterlevelPage {
        let finished_maps = &BTreeSet::new();
        InterlevelPage::new(&self.0, &facts("MAP01", finished_maps), seed)
    }

    /// The tics at which another frame shows.
    fn changes(&self, seed: u64, tics: u32) -> Vec<u32> {
        let mut page = self.start(seed);
        (1..=tics).filter(|_| page.tic()).collect()
    }
}

fn facts<'a>(
    map: &str,
    finished_maps: &'a BTreeSet<LumpName>,
) -> InterlevelFacts<'a> {
    InterlevelFacts {
        map: Some(name(map)),
        entering: false,
        secret_map: false,
        secret_visited: false,
        finished_maps,
    }
}

#[test]
fn frames_take_turns_and_start_over() {
    let frames = [(Duration::Fixed(3), false), (Duration::Fixed(1), false)];
    let page = page(&frames, Vec::new());
    assert_eq!(page.changes(0, 11), [3, 4, 7, 8, 11]);
    let mut running = page.start(0);
    let mut shown = || {
        let shown = running.pictures().next().unwrap();
        running.tic();
        shown
    };
    let [first, second] = ["F0", "F1"].map(|it| (name(it), [1, 2]));
    let expected = [first, first, first, second, first];
    assert_eq!([(); 5].map(|()| shown()), expected);
}

#[test]
fn an_endless_frame_stays() {
    let frames = [(Duration::Fixed(2), false), (Duration::Endless, true)];
    assert_eq!(page(&frames, Vec::new()).changes(0, 500), [2]);
}

#[test]
fn random_frames_last_from_the_shortest_to_the_longest_time() {
    let random = Duration::Random { least: 4, most: 6 };
    let page = page(&[(random, false)], Vec::new());
    let mut lengths = BTreeSet::new();
    let mut last = 0;
    for tic in page.changes(1, 1000) {
        lengths.insert(tic - last);
        last = tic;
    }
    assert_eq!(lengths, [4, 5, 6].into());
}

#[test]
fn a_random_start_shortens_the_first_frame_once() {
    let page = page(&[(Duration::Fixed(5), true)], Vec::new());
    let mut starts = BTreeSet::new();
    for seed in 0..100 {
        let changes = page.changes(seed, 20);
        starts.insert(changes[0]);
        assert!(changes.windows(2).all(|it| it[1] - it[0] == 5));
    }
    assert_eq!(starts, [1, 2, 3, 4, 5].into());
}

#[test]
fn conditions_ask_about_the_map_and_the_maps_before() {
    let finished = ["E1M2", "E2M3"].map(name).into();
    let first = facts("E1M3", &finished);
    let later = InterlevelFacts {
        entering: true,
        secret_map: true,
        secret_visited: true,
        ..facts("MAP31", &finished)
    };
    let nowhere = InterlevelFacts { map: None, ..first };
    for (condition, expected) in [
        (Condition::MapAbove(2), [true, true, false]),
        (Condition::MapAbove(3), [false, true, false]),
        (Condition::MapIs(3), [true, false, false]),
        // Another episode's third map does not count.
        (Condition::Visited(3), [false, false, false]),
        (Condition::Visited(2), [true, false, false]),
        (Condition::NotSecret, [true, false, true]),
        (Condition::SecretVisited, [false, true, false]),
        (Condition::Tallies, [true, false, true]),
        (Condition::Entering, [false, true, false]),
    ] {
        let holds = [first, later, nowhere].map(|it| it.holds(condition));
        assert_eq!(holds, expected, "{condition:?}");
    }
}

#[test]
fn a_layer_and_an_animation_need_all_their_conditions() {
    let finished = BTreeSet::new();
    let facts = facts("MAP05", &finished);
    let shows = |layer: Vec<_>, animation: Vec<_>| {
        let mut page = page(&[(Duration::Endless, false)], animation);
        page.0.layers[0].conditions = layer;
        InterlevelPage::new(&page.0, &facts, 0).pictures().count() == 1
    };
    let [holds, fails] = [Condition::MapIs(5), Condition::Entering];
    assert!(shows(vec![], vec![]));
    assert!(shows(vec![holds], vec![holds, holds]));
    assert!(!shows(vec![fails], vec![]));
    assert!(!shows(vec![holds], vec![holds, fails]));
}
