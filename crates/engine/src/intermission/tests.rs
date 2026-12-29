use redlink_definitions::{GameMission, MapNamingScheme};
use redlink_resources::LumpName;

use super::{
    Intermission, IntermissionInput, IntermissionPage, NEXT_LOCATION_TICS,
    NO_STATE_TICS,
};
use crate::finale::FinalePage;
use crate::{ExitKind, MapExitRoute, MapPoint, RuntimeLevel};

const TIC: f64 = 1.0 / 35.0;

fn name(map: &str) -> LumpName {
    LumpName::parse(map).unwrap()
}

/// The intermission after leaving `map` with every next map present.
fn leave(map: &str, exit: ExitKind) -> Intermission {
    leave_with_maps(map, exit, true)
}

fn leave_with_maps(
    map: &str,
    exit: ExitKind,
    map_exists: bool,
) -> Intermission {
    let map = name(map);
    let (naming_scheme, mission) = if map.as_str().starts_with("MAP") {
        (MapNamingScheme::Numbered, GameMission::DoomII)
    } else {
        (MapNamingScheme::Episodes, GameMission::Doom)
    };
    let level =
        RuntimeLevel::test_level(&[(0., 128.)], &[], MapPoint { x: 0., y: 0. });
    Intermission::new(&IntermissionInput {
        map,
        naming_scheme,
        mission,
        route: MapExitRoute::new(naming_scheme, map, None, exit, |_| {
            map_exists
        }),
        level: &level,
        level_tics: 35 * 60,
        did_secret: exit == ExitKind::Secret,
    })
}

/// Runs `tics`, pressing on the first, and returns the maps asked for.
fn run(
    intermission: &mut Intermission,
    tics: u32,
    mut button: bool,
) -> Vec<LumpName> {
    (0..tics)
        .filter_map(|_| {
            intermission.advance(TIC, std::mem::take(&mut button)).next_map
        })
        .collect()
}

/// Shows the tallies in full, then moves on from the next location.
fn press_through(intermission: &mut Intermission) -> Vec<LumpName> {
    for _ in 0..3 {
        assert!(run(intermission, 1, true).is_empty());
    }
    run(intermission, NO_STATE_TICS, false)
}

fn typed(intermission: &Intermission) -> Option<String> {
    match intermission.page() {
        IntermissionPage::Finale(FinalePage::Text(text)) => {
            Some(text.to_owned())
        }
        _ => None,
    }
}

#[test]
fn presses_lead_through_the_stats_and_next_location_to_the_next_map() {
    let mut intermission = leave("E1M1", ExitKind::Normal);
    run(&mut intermission, 1, true);
    assert!(matches!(
        intermission.page(),
        IntermissionPage::Stats(stats) if stats.seconds() == Some(60)
    ));
    run(&mut intermission, 1, true);
    assert!(matches!(
        intermission.page(),
        IntermissionPage::NextLocation { destination, pointer_on: false }
            if destination == Some(name("E1M2"))
    ));
    run(&mut intermission, 1, true);
    assert!(run(&mut intermission, NO_STATE_TICS - 1, false).is_empty());
    assert_eq!(run(&mut intermission, 1, false), [name("E1M2")]);
    assert!(run(&mut intermission, 350, true).is_empty());
    assert!(matches!(
        intermission.page(),
        IntermissionPage::NextLocation { .. }
    ));
}

#[test]
fn the_next_location_moves_on_by_itself() {
    let mut intermission = leave("MAP01", ExitKind::Normal);
    run(&mut intermission, 1, true);
    run(&mut intermission, 1, true);
    let wait = NEXT_LOCATION_TICS + NO_STATE_TICS;
    assert!(run(&mut intermission, wait - 1, false).is_empty());
    assert_eq!(run(&mut intermission, 1, false), [name("MAP02")]);
}

#[test]
fn a_missing_next_map_leaves_the_next_location_standing() {
    let mut intermission = leave_with_maps("E1M1", ExitKind::Normal, false);
    assert!(press_through(&mut intermission).is_empty());
    assert!(matches!(
        intermission.page(),
        IntermissionPage::NextLocation { destination: None, .. }
    ));
}

#[test]
fn an_episodes_last_map_goes_straight_to_its_finale() {
    for (map, bunny) in [("E1M8", false), ("E3M8", true)] {
        let mut intermission = leave(map, ExitKind::Normal);
        assert_eq!(typed(&intermission).as_deref(), Some(""));
        // A press neither skips nor speeds up Doom's text.
        run(&mut intermission, 10 + 3 * 4, true);
        assert_eq!(typed(&intermission).map(|text| text.len()), Some(4));
        while typed(&intermission).is_some() {
            assert!(run(&mut intermission, 1, true).is_empty());
        }
        match intermission.page() {
            IntermissionPage::Finale(FinalePage::Art) => assert!(!bunny),
            IntermissionPage::Finale(FinalePage::BunnyScroll(0)) => {
                assert!(bunny);
            }
            _ => panic!("{map} should end in art"),
        }
    }
}

#[test]
fn a_map_groups_finale_takes_a_press_after_a_delay() {
    let mut intermission = leave("MAP06", ExitKind::Normal);
    assert!(press_through(&mut intermission).is_empty());
    assert_eq!(typed(&intermission).as_deref(), Some(""));
    assert!(run(&mut intermission, 49, true).is_empty());
    assert_eq!(run(&mut intermission, 1, true), [name("MAP07")]);
    assert!(typed(&intermission).is_some());
}

#[test]
fn a_map_groups_finale_without_a_next_map_is_the_end() {
    let mut intermission = leave_with_maps("MAP06", ExitKind::Normal, false);
    press_through(&mut intermission);
    run(&mut intermission, 49, false);
    assert!(run(&mut intermission, 1, true).is_empty());
    assert!(matches!(
        intermission.page(),
        IntermissionPage::Finale(FinalePage::TheEnd)
    ));
}

#[test]
fn the_last_map_ends_in_the_cast_call() {
    let mut intermission = leave("MAP30", ExitKind::Normal);
    press_through(&mut intermission);
    run(&mut intermission, 49, false);
    run(&mut intermission, 1, true);
    assert!(matches!(
        intermission.page(),
        IntermissionPage::Finale(FinalePage::Cast(cast))
            if cast.name() == "ZOMBIEMAN"
    ));
    assert!(intermission.advance(TIC, true).page_changed);
}

#[test]
fn a_press_between_tics_waits_for_the_next() {
    let mut intermission = leave("E1M1", ExitKind::Normal);
    assert!(!intermission.advance(TIC / 4.0, true).page_changed);
    assert!(intermission.advance(TIC, false).page_changed);
    assert!(matches!(
        intermission.page(),
        IntermissionPage::Stats(stats) if stats.done()
    ));
}

#[test]
fn frame_lengths_do_not_change_the_pace() {
    let pages = [1, 4].map(|frames_per_tic| {
        let mut intermission = leave("E1M1", ExitKind::Normal);
        for _ in 0..70 * frames_per_tic {
            intermission.advance(TIC / f64::from(frames_per_tic), false);
        }
        let IntermissionPage::Stats(stats) = intermission.page() else {
            panic!("the stats should still count");
        };
        [0, 1, 2].map(|index| stats.percent(index))
    });
    assert_eq!(pages[0], pages[1]);
}
