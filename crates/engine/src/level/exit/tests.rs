use redlink_definitions::MapNamingScheme::{self, Episodes, Numbered};
use redlink_definitions::{
    Ending, FinaleDefinition, FinaleKind, MapEntry, Setting,
};
use redlink_resources::LumpName;

use super::MapExitRoute;
use crate::ExitKind::{self, Normal, Secret};

fn route(
    scheme: MapNamingScheme,
    map: &str,
    exit: ExitKind,
    map_exists: bool,
) -> MapExitRoute {
    let map = LumpName::parse(map).unwrap();
    MapExitRoute::new(scheme, map, None, exit, |_| map_exists)
}

fn destination(
    scheme: MapNamingScheme,
    map: &str,
    exit: ExitKind,
) -> Option<String> {
    route(scheme, map, exit, true)
        .destination
        .map(|next| next.as_str().to_owned())
}

#[test]
fn episode_exits_lead_on_to_the_secret_map_and_back() {
    for (map, exit, next) in [
        ("E1M1", Normal, Some("E1M2")),
        ("E1M7", Normal, Some("E1M8")),
        ("E1M8", Normal, None),
        ("E1M3", Secret, Some("E1M9")),
        ("E1M9", Normal, Some("E1M4")),
        ("E2M9", Normal, Some("E2M6")),
        ("E3M9", Normal, Some("E3M7")),
        ("E4M9", Normal, Some("E4M3")),
        ("MAP01", Normal, None),
    ] {
        assert_eq!(destination(Episodes, map, exit).as_deref(), next, "{map}");
    }
}

#[test]
fn numbered_exits_lead_on_to_the_secret_maps_and_back() {
    for (map, exit, next) in [
        ("MAP01", Normal, Some("MAP02")),
        ("MAP09", Normal, Some("MAP10")),
        ("MAP15", Normal, Some("MAP16")),
        ("MAP15", Secret, Some("MAP31")),
        ("MAP31", Secret, Some("MAP32")),
        ("MAP31", Normal, Some("MAP16")),
        ("MAP32", Normal, Some("MAP16")),
        ("MAP30", Normal, None),
        ("MAP00", Normal, None),
        ("E1M1", Normal, None),
    ] {
        assert_eq!(destination(Numbered, map, exit).as_deref(), next, "{map}");
    }
}

#[test]
fn finales_follow_the_episode_ends_and_map_groups() {
    for (scheme, map, exit, finale) in [
        (Episodes, "E1M8", Normal, true),
        (Episodes, "E1M7", Normal, false),
        (Numbered, "MAP06", Normal, true),
        (Numbered, "MAP07", Normal, false),
        (Numbered, "MAP11", Normal, true),
        (Numbered, "MAP15", Normal, false),
        (Numbered, "MAP15", Secret, true),
        (Numbered, "MAP20", Normal, true),
        (Numbered, "MAP30", Normal, true),
        (Numbered, "MAP31", Normal, false),
        (Numbered, "MAP31", Secret, true),
    ] {
        let route = route(scheme, map, exit, true);
        assert_eq!(route.finale_before_destination, finale, "{map} {exit:?}");
    }
}

#[test]
fn a_missing_next_map_leaves_no_destination() {
    let route = route(Episodes, "E1M3", Secret, false);
    assert_eq!(route.destination, None);
    assert!(route.secret_exit);
}

#[test]
fn a_map_entry_leads_where_it_says() {
    let lump = |name: &str| LumpName::parse(name).unwrap();
    let next = |scheme, map, [next, secret]: [&str; 2], exit| {
        let named = |name: &str| (!name.is_empty()).then(|| lump(name));
        let entry = MapEntry {
            next: named(next),
            next_secret: named(secret),
            ..MapEntry::default()
        };
        let entry = Some(&entry);
        MapExitRoute::new(scheme, lump(map), entry, exit, |_| true)
            .destination
            .map(|next| next.as_str().to_owned())
    };
    for (scheme, map, keys, normal, secret) in [
        (Numbered, "MAP11", ["MAP40", "MAP43"], "MAP40", "MAP43"),
        (Numbered, "MAP30", ["MAP31", ""], "MAP31", "MAP31"),
        (Episodes, "E1M8", ["E2M1", ""], "E2M1", "E2M1"),
        // Without `nextsecret` both exits lead to the same map, even where
        // the original has a secret one.
        (Numbered, "MAP15", ["", ""], "MAP16", "MAP16"),
        (Episodes, "E1M3", ["", "E5M1"], "E1M4", "E5M1"),
        // Maps the original does not have follow each other.
        (Numbered, "MAP00", ["", ""], "MAP01", "MAP01"),
        (Numbered, "MAP100", ["", ""], "MAP101", "MAP101"),
        (Episodes, "E5M1", ["", ""], "E5M2", "E5M2"),
        (Episodes, "E1M10", ["", ""], "E1M11", "E1M11"),
    ] {
        let to = |exit| next(scheme, map, keys, exit);
        assert_eq!(to(Normal).as_deref(), Some(normal), "{map}");
        assert_eq!(to(Secret).as_deref(), Some(secret), "{map}");
    }
    for (scheme, map) in
        [(Numbered, "MAP30"), (Episodes, "E1M8"), (Episodes, "E5M8")]
    {
        assert_eq!(next(scheme, map, ["", ""], Normal), None, "{map}");
    }
}

#[test]
fn a_map_entry_adds_and_clears_stories() {
    let given = || Some(Setting::Given("Well done.".to_owned()));
    let cleared = Some(Setting::Cleared);
    let finale = |map: &str, exit, story: &Option<_>, secret: &Option<_>| {
        let entry = MapEntry {
            story: story.clone(),
            secret_story: secret.clone(),
            ..MapEntry::default()
        };
        let map = LumpName::parse(map).unwrap();
        MapExitRoute::new(Numbered, map, Some(&entry), exit, |_| true)
            .finale_before_destination
    };
    assert!(finale("MAP07", Normal, &given(), &None));
    assert!(!finale("MAP07", Secret, &given(), &None));
    assert!(finale("MAP07", Secret, &None, &given()));
    // Whatever is left out stays as in the original.
    assert!(finale("MAP06", Normal, &None, &given()));
    assert!(finale("MAP15", Secret, &given(), &None));
    assert!(!finale("MAP06", Normal, &cleared, &None));
    assert!(!finale("MAP15", Secret, &None, &cleared));
    // The cast call still comes.
    assert!(finale("MAP30", Normal, &cleared, &None));
}

#[test]
fn the_originals_endings_come_after_the_last_maps() {
    for (scheme, map, exit, ending, tallies) in [
        (Numbered, "MAP30", Normal, Some(Ending::CastCall), true),
        (Numbered, "MAP30", Secret, None, true),
        (Numbered, "MAP29", Normal, None, true),
        (Episodes, "E1M8", Normal, Some(Ending::Classic), false),
        (Episodes, "E1M8", Secret, Some(Ending::Classic), false),
        (Episodes, "E3M8", Normal, Some(Ending::Bunny), false),
        (Episodes, "E3M7", Normal, None, true),
    ] {
        let route = route(scheme, map, exit, true);
        assert_eq!(route.ending, ending, "{map} {exit:?}");
        assert_eq!(route.shows_tallies, tallies, "{map} {exit:?}");
        assert!(route.shows_next_map);
        assert!(ending.is_none() || route.destination.is_none());
    }
}

#[test]
fn a_map_entry_ends_the_game_or_lets_it_go_on() {
    let credit = Ending::Picture(LumpName::parse("CREDIT").unwrap());
    let leave = |scheme, map: &str, ending, next: Option<&str>, exit| {
        let entry = MapEntry {
            ending,
            next: next.map(|it| LumpName::parse(it).unwrap()),
            ..MapEntry::default()
        };
        let map = LumpName::parse(map).unwrap();
        MapExitRoute::new(scheme, map, Some(&entry), exit, |_| true)
    };
    let given = |ending| Some(Setting::Given(ending));
    for (scheme, map, wanted, ending) in [
        (Numbered, "MAP07", Ending::Classic, Ending::CastCall),
        (Numbered, "MAP07", credit, credit),
        (Numbered, "MAP30", Ending::Bunny, Ending::Bunny),
        (Episodes, "E3M5", Ending::Classic, Ending::Bunny),
        (Episodes, "E2M5", Ending::Classic, Ending::Classic),
    ] {
        let route = leave(scheme, map, given(wanted), Some("MAP05"), Normal);
        assert_eq!(route.ending, Some(ending), "{map} {wanted:?}");
        assert_eq!(route.destination, None);
        assert!(route.finale_before_destination);
        assert!(!route.shows_next_map);
        // A secret exit never ends the game.
        let secret = leave(scheme, map, given(wanted), Some("MAP05"), Secret);
        assert_eq!(secret.ending, None, "{map} {wanted:?}");
        assert_eq!(secret.destination, LumpName::parse("MAP05").ok());
    }
    // Doom has no demon, so the original's ending stays.
    let demon = leave(Numbered, "MAP30", given(Ending::Demon), None, Normal);
    assert_eq!(demon.ending, Some(Ending::CastCall));
    for (scheme, map, next) in
        [(Numbered, "MAP30", "MAP31"), (Episodes, "E1M8", "E1M9")]
    {
        let route = leave(scheme, map, Some(Setting::Cleared), None, Normal);
        assert_eq!(route.ending, None);
        assert_eq!(route.destination, LumpName::parse(next).ok());
        assert!(route.shows_tallies);
    }
}

#[test]
fn a_map_entry_decides_on_the_tallies_before_an_ending() {
    let tallies = |scheme, map: &str, no_intermission, ending| {
        let entry = MapEntry { no_intermission, ending, ..MapEntry::default() };
        let map = LumpName::parse(map).unwrap();
        MapExitRoute::new(scheme, map, Some(&entry), Normal, |_| true)
            .shows_tallies
    };
    let ending = Some(Setting::Given(Ending::CastCall));
    assert!(!tallies(Numbered, "MAP07", Some(true), ending));
    assert!(tallies(Numbered, "MAP07", None, ending));
    assert!(tallies(Numbered, "MAP07", Some(true), None));
    assert!(!tallies(Episodes, "E1M8", None, None));
    assert!(tallies(Episodes, "E1M8", Some(false), None));
}

#[test]
fn a_wads_own_ending_may_go_on_to_the_next_map() {
    for goes_on in [false, true] {
        let ending = Ending::Own(Box::leak(Box::new(FinaleDefinition {
            background: LumpName::parse("CREDIT").unwrap(),
            music: LumpName::parse("D_VICTOR").unwrap(),
            music_loops: true,
            goes_on,
            kind: FinaleKind::Picture,
        })));
        let entry = MapEntry {
            ending: Some(Setting::Given(ending)),
            ..MapEntry::default()
        };
        let map = LumpName::parse("MAP07").unwrap();
        let route =
            MapExitRoute::new(Numbered, map, Some(&entry), Normal, |_| true);
        assert_eq!(route.ending, Some(ending));
        assert!(route.finale_before_destination && !route.shows_next_map);
        let next = LumpName::parse("MAP08").ok().filter(|_| goes_on);
        assert_eq!(route.destination, next);
    }
}
