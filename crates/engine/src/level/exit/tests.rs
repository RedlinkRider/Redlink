use redlink_definitions::MapNamingScheme::{self, Episodes, Numbered};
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
    MapExitRoute::new(scheme, map, exit, |_| map_exists)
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
