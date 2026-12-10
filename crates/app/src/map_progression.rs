use redlink_definitions::{GameMission, MapNamingScheme};
use redlink_engine::{CheatAction, ExitKind};
use redlink_resources::{LumpName, Namespace, ResourceStore};

pub(super) fn picture_names(
    resources: &ResourceStore,
    edition: &str,
    naming_scheme: MapNamingScheme,
    current: LumpName,
) -> Vec<LumpName> {
    let mut names = vec![
        intermission_background(naming_scheme, current),
        map_title_picture(current),
    ];
    names.extend(
        [
            "WIF", "WIENTER", "WIOSTK", "WIOSTI", "WISCRT2", "WITIME",
            "WICOLON", "WIPCNT", "WIMINUS", "WIPAR",
        ]
        .into_iter()
        .map(|name| LumpName::parse(name).ok()),
    );
    names.extend(
        (0..=9).map(|digit| LumpName::parse(&format!("WINUM{digit}")).ok()),
    );
    for exit in [ExitKind::Normal, ExitKind::Secret] {
        if let Some(destination) =
            resolve_map_exit_route(resources, naming_scheme, current, exit)
                .and_then(|route| route.destination)
        {
            names.push(map_title_picture(destination));
        }
    }
    names.push(finale_picture(edition, naming_scheme, current));
    if let Some(finale) = redlink_definitions::finale_text(
        current.as_str(),
        game_mission(resources, naming_scheme),
    ) {
        names.push(LumpName::parse(finale.flat).ok());
    }
    if current.as_str() == BUNNY_MAP {
        names.extend(
            std::iter::once("PFUB2".to_owned())
                .chain((0..=6).map(|stage| format!("END{stage}")))
                .map(|name| LumpName::parse(&name).ok()),
        );
    }
    names.extend(
        episode_map_picture_names(current)
            .map(|name| LumpName::parse(&name).ok()),
    );
    if naming_scheme == MapNamingScheme::Numbered
        && current.as_str() == CAST_MAP
    {
        names.push(LumpName::parse(CAST_BACKDROP).ok());
        names.extend(cast_picture_names(resources).map(Some));
    }
    let mut names: Vec<_> = names
        .into_iter()
        .flatten()
        .filter(|&name| {
            [Namespace::Global, Namespace::Flats, Namespace::Sprites]
                .into_iter()
                .any(|namespace| resources.find(namespace, name).is_some())
        })
        .collect();
    let mut seen = std::collections::HashSet::new();
    names.retain(|name| seen.insert(*name));
    names
}

/// The episode map's animation frames, splat and pointers. Source:
/// `WI_loadData`.
fn episode_map_picture_names(map: LumpName) -> impl Iterator<Item = String> {
    let episode = parse_episode_map(map.as_str()).map(|(episode, _)| episode);
    let animations = episode
        .and_then(redlink_definitions::episode_map)
        .map_or(&[][..], |map| map.animations);
    let frames =
        animations.iter().enumerate().flat_map(move |(index, animation)| {
            (0..animation.frames).map(move |frame| {
                format!("WIA{}{index:02}{frame:02}", episode.unwrap_or(1) - 1)
            })
        });
    let markers = (!animations.is_empty())
        .then_some(["WISPLAT", "WIURH0", "WIURH1"])
        .into_iter()
        .flatten()
        .map(str::to_owned);
    frames.chain(markers)
}

/// The map whose finale goes on to the cast call. Source: `F_Ticker`.
pub(super) const CAST_MAP: &str = "MAP30";

/// The map whose finale scrolls to the bunny. Source: `F_BunnyScroll`.
pub(super) const BUNNY_MAP: &str = "E3M8";

pub(super) fn finale_picture(
    edition: &str,
    naming_scheme: MapNamingScheme,
    map: LumpName,
) -> Option<LumpName> {
    if naming_scheme == MapNamingScheme::Numbered && map.as_str() == "MAP30" {
        return LumpName::parse("ENDPIC").ok();
    }
    match (edition, map.as_str()) {
        ("doom-shareware", "E1M8") => LumpName::parse("HELP2").ok(),
        (_, "E1M8") => LumpName::parse("CREDIT").ok(),
        (_, "E2M8") => LumpName::parse("VICTORY2").ok(),
        (_, "E3M8") => LumpName::parse("PFUB1").ok(),
        (_, "E4M8") => LumpName::parse("ENDPIC").ok(),
        _ => None,
    }
}

pub(super) fn intermission_background(
    naming_scheme: MapNamingScheme,
    map: LumpName,
) -> Option<LumpName> {
    if naming_scheme == MapNamingScheme::Numbered {
        return LumpName::parse("INTERPIC").ok();
    }
    let bytes = map.as_str().as_bytes();
    let episode = bytes.get(1).copied()?.checked_sub(b'0')?.checked_sub(1)?;
    if episode > 3 {
        return None;
    }
    let name = if episode == 3 {
        "INTERPIC".to_owned()
    } else {
        format!("WIMAP{episode}")
    };
    LumpName::parse(&name).ok()
}

pub(super) fn map_title_picture(map: LumpName) -> Option<LumpName> {
    let name = map.as_str();
    if let Some(mission) = name.strip_prefix("MAP") {
        let mission: u8 = mission.parse().ok()?;
        return LumpName::parse(&format!(
            "CWILV{:02}",
            mission.checked_sub(1)?
        ))
        .ok();
    }
    let (episode, mission) = parse_episode_map(name)?;
    LumpName::parse(&format!("WILV{}{}", episode - 1, mission - 1)).ok()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct MapExitRoute {
    pub(super) destination: Option<LumpName>,
    pub(super) finale_before_destination: bool,
    pub(super) secret_exit: bool,
}

pub(super) fn cheat_destination(
    resources: &ResourceStore,
    naming_scheme: MapNamingScheme,
    action: CheatAction,
) -> Option<LumpName> {
    let CheatAction::LevelWarp { first, second } = action else {
        return None;
    };
    let name = match naming_scheme {
        MapNamingScheme::Episodes
            if (1..=4).contains(&first) && (1..=9).contains(&second) =>
        {
            format!("E{first}M{second}")
        }
        MapNamingScheme::Numbered if first != 0 || second != 0 => {
            format!("MAP{first}{second}")
        }
        _ => return None,
    };
    let destination = LumpName::parse(&name).ok()?;
    resources.find_map(destination).map(|_| destination)
}

pub(super) fn resolve_map_exit_route(
    resources: &ResourceStore,
    naming_scheme: MapNamingScheme,
    current: LumpName,
    exit: ExitKind,
) -> Option<MapExitRoute> {
    let name = current.as_str();
    let numbered = naming_scheme == MapNamingScheme::Numbered;
    let destination = if numbered {
        doom_ii_destination(resources, name, exit)
    } else {
        doom_i_destination(resources, name, exit)
    };
    let finale_before_destination = match (numbered, name, exit) {
        (true, "MAP06" | "MAP11" | "MAP20", ExitKind::Normal) => true,
        (true, "MAP15" | "MAP31", ExitKind::Secret) => true,
        (true, "MAP30", ExitKind::Normal) => true,
        (_, map, ExitKind::Normal) if map.ends_with("M8") => true,
        _ => false,
    };
    Some(MapExitRoute {
        destination,
        finale_before_destination,
        secret_exit: exit == ExitKind::Secret,
    })
}

fn doom_i_destination(
    resources: &ResourceStore,
    map: &str,
    exit: ExitKind,
) -> Option<LumpName> {
    let (episode, mission) = parse_episode_map(map)?;
    let next = match (mission, exit) {
        (_, ExitKind::Secret) => 9,
        (8, ExitKind::Normal) => return None,
        (9, ExitKind::Normal) => match episode {
            1 => 4,
            2 => 6,
            3 => 7,
            4 => 3,
            _ => return None,
        },
        (mission, ExitKind::Normal) => mission.saturating_add(1),
    };
    let marker = LumpName::parse(&format!("E{episode}M{next}")).ok()?;
    resources.find_map(marker).map(|_| marker)
}

fn doom_ii_destination(
    resources: &ResourceStore,
    map: &str,
    exit: ExitKind,
) -> Option<LumpName> {
    let mission = parse_commercial_map(map)?;
    let next = match (mission, exit) {
        (15, ExitKind::Secret) => 31,
        (31, ExitKind::Secret) => 32,
        (31 | 32, ExitKind::Normal) => 16,
        (30, ExitKind::Normal) => return None,
        (mission, ExitKind::Normal) => mission.saturating_add(1),
        (mission, ExitKind::Secret) => mission.saturating_add(1),
    };
    let marker = LumpName::parse(&format!("MAP{next:02}")).ok()?;
    resources.find_map(marker).map(|_| marker)
}

fn parse_episode_map(map: &str) -> Option<(u8, u8)> {
    let bytes = map.as_bytes();
    if bytes.len() != 4
        || bytes.first() != Some(&b'E')
        || bytes.get(2) != Some(&b'M')
    {
        return None;
    }
    let episode = bytes.get(1).copied()?.checked_sub(b'0')?;
    let mission = bytes.get(3).copied()?.checked_sub(b'0')?;
    ((1..=4).contains(&episode) && (1..=9).contains(&mission))
        .then_some((episode, mission))
}

fn parse_commercial_map(map: &str) -> Option<u8> {
    let mission = map.strip_prefix("MAP")?.parse().ok()?;
    (1..=99).contains(&mission).then_some(mission)
}

/// The picture behind the cast call. Source: `F_CastDrawer`.
pub(super) const CAST_BACKDROP: &str = "BOSSBACK";

/// The front view of every frame the cast walks, attacks and dies in.
fn cast_picture_names(
    resources: &ResourceStore,
) -> impl Iterator<Item = LumpName> + '_ {
    redlink_definitions::CAST_CALL.iter().flat_map(move |member| {
        let states = member.class.definition().states;
        [states.see, states.melee, states.missile, states.death]
            .into_iter()
            .flatten()
            .flat_map(|sequence| sequence.states)
            .flat_map(move |states| {
                states.frames.chars().filter_map(move |frame| {
                    resources
                        .sprite_rotation(states.sprite, frame, 1)
                        .map(|rotation| rotation.lump)
                })
            })
    })
}

/// The game whose original strings the mounted IWAD uses.
pub(crate) fn game_mission(
    resources: &ResourceStore,
    naming_scheme: MapNamingScheme,
) -> GameMission {
    resources.base_iwad_profile().map_or_else(
        || GameMission::for_scheme(naming_scheme),
        |profile| profile.mission,
    )
}

#[cfg(test)]
mod tests {
    use redlink_definitions::MapNamingScheme;
    use redlink_engine::CheatAction;
    use redlink_resources::ResourceStore;

    use super::cheat_destination;

    #[test]
    fn missing_cheat_maps_are_ignored() {
        let resources = ResourceStore::new();
        assert_eq!(
            cheat_destination(
                &resources,
                MapNamingScheme::Episodes,
                CheatAction::LevelWarp { first: 1, second: 2 },
            ),
            None
        );
        assert_eq!(
            cheat_destination(
                &resources,
                MapNamingScheme::Numbered,
                CheatAction::LevelWarp { first: 3, second: 0 },
            ),
            None
        );
    }

    #[test]
    fn rejects_invalid_episode_and_zero_numbered_map() {
        let resources = ResourceStore::new();
        assert_eq!(
            cheat_destination(
                &resources,
                MapNamingScheme::Episodes,
                CheatAction::LevelWarp { first: 5, second: 1 },
            ),
            None
        );
        assert_eq!(
            cheat_destination(
                &resources,
                MapNamingScheme::Numbered,
                CheatAction::LevelWarp { first: 0, second: 0 },
            ),
            None
        );
    }
}
