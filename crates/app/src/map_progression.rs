//! Which map follows another, and the pictures the intermission and finale
//! screens need for it.

use std::collections::BTreeSet;

use redlink_definitions::{
    CastFrame, Ending, FinaleDefinition, FinaleKind, GameDefinitions,
    GameMission, MapNamingScheme, parse_episode_map,
};
use redlink_engine::{CheatAction, ExitKind, MapExitRoute};
use redlink_resources::{LumpName, Namespace, ResourceStore};

pub(super) fn picture_names(
    game: &GameDefinitions,
    resources: &ResourceStore,
    edition: &str,
    naming_scheme: MapNamingScheme,
    current: LumpName,
) -> Vec<LumpName> {
    let mut names = vec![
        intermission_background(naming_scheme, current),
        exit_picture(game, current),
        map_title_picture(game, current),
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
    let mut animations = vec![exit_animation(game, current)];
    for exit in [ExitKind::Normal, ExitKind::Secret] {
        let route = map_exit_route(resources, naming_scheme, current, exit);
        if let Some(ending) = route.ending {
            names.extend(ending_picture_names(
                game,
                resources,
                (edition, naming_scheme, current),
                ending,
            ));
        }
        if let Some(destination) = route.destination {
            names.push(map_title_picture(game, destination));
            names.push(enter_picture(game, current, destination));
            animations.push(enter_animation(game, destination));
        }
    }
    let pages = animations.into_iter().flatten();
    let pages = pages.filter_map(|it| resources.interlevel(it));
    names.extend(pages.flat_map(|it| it.pictures().map(Some)));
    let mission = game_mission(resources, naming_scheme);
    names.push(story_backdrop(game, mission, current));
    names.extend(
        episode_map_picture_names(current)
            .map(|name| LumpName::parse(&name).ok()),
    );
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

/// The pictures of an ending after `map`.
fn ending_picture_names(
    game: &GameDefinitions,
    resources: &ResourceStore,
    (edition, naming_scheme, map): (&str, MapNamingScheme, LumpName),
    ending: Ending,
) -> Vec<Option<LumpName>> {
    let mut names = vec![finale_picture(edition, naming_scheme, map, ending)];
    match ending {
        Ending::Bunny => names.extend(
            ["PFUB1", "PFUB2"]
                .map(str::to_owned)
                .into_iter()
                .chain((0..=6).map(|stage| format!("END{stage}")))
                .map(|name| LumpName::parse(&name).ok()),
        ),
        Ending::CastCall => {
            names.push(cast_background(game));
            names.extend(cast_picture_names(game, resources).map(Some));
        }
        Ending::Own(own) => match &own.kind {
            FinaleKind::Picture => {}
            FinaleKind::BunnyScroll(bunny) => {
                names.push(Some(bunny.other_picture));
                names.extend(bunny.closing_pictures.iter().copied().map(Some));
            }
            FinaleKind::CastCall(_) => {
                names.extend(cast_frames(own).map(|it| Some(it.picture)));
            }
        },
        Ending::Classic | Ending::Picture(_) | Ending::Demon => {}
    }
    names
}

/// The frames of a WAD's own cast call; none for another ending.
pub(super) fn cast_frames(
    ending: &FinaleDefinition,
) -> impl Iterator<Item = &CastFrame> {
    let cast = match &ending.kind {
        FinaleKind::CastCall(cast) => &cast[..],
        _ => &[],
    };
    cast.iter().flat_map(|member| member.alive.iter().chain(&member.death))
}

/// The pictures that endings after `current` show in other colors, each with
/// its palette translation.
pub(super) fn translated_pictures(
    resources: &ResourceStore,
    naming_scheme: MapNamingScheme,
    current: LumpName,
) -> BTreeSet<[LumpName; 2]> {
    [ExitKind::Normal, ExitKind::Secret]
        .into_iter()
        .map(|exit| map_exit_route(resources, naming_scheme, current, exit))
        .filter_map(|route| route.own_ending())
        .flat_map(cast_frames)
        .filter_map(|frame| Some([frame.picture, frame.translation?]))
        .collect()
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
                redlink_definitions::episode_animation_lump(
                    episode.unwrap_or(1),
                    index,
                    frame,
                )
            })
        });
    let markers = (!animations.is_empty())
        .then_some(["WISPLAT", "WIURH0", "WIURH1"])
        .into_iter()
        .flatten()
        .map(str::to_owned);
    frames.chain(markers)
}

/// The picture that ends the game, or is behind what does, after `map`: a WAD's own or that of the
/// episode. Source: `F_Drawer`.
pub(super) fn finale_picture(
    edition: &str,
    naming_scheme: MapNamingScheme,
    map: LumpName,
    ending: Ending,
) -> Option<LumpName> {
    match ending {
        Ending::Picture(picture) => return Some(picture),
        Ending::Own(own) => return Some(own.background),
        _ => {}
    }
    let name = match (naming_scheme, map.as_str().get(..2)?) {
        (MapNamingScheme::Numbered, _) => "ENDPIC",
        (_, "E1") if edition == "doom-shareware" => "HELP2",
        (_, "E1") => "CREDIT",
        (_, "E2") => "VICTORY2",
        (_, "E3") => "PFUB1",
        (_, "E4") => "ENDPIC",
        _ => return None,
    };
    LumpName::parse(name).ok()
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

/// The picture a WAD puts behind the tallies of `map`, instead of the
/// original's and its animations. Source: `exitpic`.
pub(super) fn exit_picture(
    game: &GameDefinitions,
    map: LumpName,
) -> Option<LumpName> {
    game.map_entry(map.as_str())?.exit_picture
}

/// The same for the page that names `destination`, entered from `map`. It
/// has its own or else that of the tallies. Source: `enterpic`.
pub(super) fn enter_picture(
    game: &GameDefinitions,
    map: LumpName,
    destination: LumpName,
) -> Option<LumpName> {
    game.map_entry(destination.as_str())
        .and_then(|entry| entry.enter_picture)
        .or_else(|| exit_picture(game, map))
}

/// The lump of the animated page that a WAD puts behind the tallies of `map`.
/// It goes before the picture, even if it cannot be used, as ID24 asks.
pub(super) fn exit_animation(
    game: &GameDefinitions,
    map: LumpName,
) -> Option<LumpName> {
    game.map_entry(map.as_str())?.exit_animation
}

/// The same for the page that names `destination`.
pub(super) fn enter_animation(
    game: &GameDefinitions,
    destination: LumpName,
) -> Option<LumpName> {
    game.map_entry(destination.as_str())?.enter_animation
}

/// Whether `map` is one of the original's secret maps, or one that a WAD
/// leads to by a secret exit.
pub(super) fn is_secret_map(game: &GameDefinitions, map: LumpName) -> bool {
    let name = map.as_str();
    matches!(name, "MAP31" | "MAP32")
        || matches!(parse_episode_map(name), Some((_, 9)))
        || game.map_entries().any(|(_, it)| it.next_secret == Some(map))
}

/// The picture of a map's title: what its `UMAPINFO` entry says, or else the
/// original's. `None` if the entry only gives the title as text.
pub(super) fn map_title_picture(
    game: &GameDefinitions,
    map: LumpName,
) -> Option<LumpName> {
    let name = map.as_str();
    if let Some(entry) = game.map_entry(name)
        && (entry.title_picture.is_some() || entry.title.is_some())
    {
        return entry.title_picture;
    }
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

/// The route for leaving `current`, among the maps the archives hold and by
/// what their `UMAPINFO` says.
pub(super) fn map_exit_route(
    resources: &ResourceStore,
    naming_scheme: MapNamingScheme,
    current: LumpName,
    exit: ExitKind,
) -> MapExitRoute {
    let game = resources.game_definitions();
    let entry = game.map_entry(current.as_str());
    MapExitRoute::new(naming_scheme, current, entry, exit, |map| {
        resources.find_map(map).is_some()
    })
}

/// The flat or picture behind the story told on leaving `map`: what a WAD's
/// `interbackdrop` says, or the original's flat, or for a story the original
/// does not have, the flat that `UMAPINFO`'s specification names. Source:
/// `F_StartFinale`.
pub(super) fn story_backdrop(
    game: &GameDefinitions,
    mission: GameMission,
    map: LumpName,
) -> Option<LumpName> {
    let entry = game.map_entry(map.as_str());
    if let Some(backdrop) = entry.and_then(|entry| entry.story_backdrop) {
        return Some(backdrop);
    }
    let classic = redlink_definitions::finale_text(map.as_str(), mission)
        .and_then(|finale| game.string(mission, &finale.flat));
    let flat = classic.or(entry.and(Some("FLOOR4_8")))?;
    LumpName::parse(flat).ok()
}

/// The picture behind the cast call. Source: `F_CastDrawer`.
pub(super) fn cast_background(game: &GameDefinitions) -> Option<LumpName> {
    LumpName::parse(game.string(GameMission::DoomII, "BGCASTCALL")?).ok()
}

/// The front view of every frame the cast walks, attacks and dies in.
fn cast_picture_names<'a>(
    game: &'a GameDefinitions,
    resources: &'a ResourceStore,
) -> impl Iterator<Item = LumpName> + 'a {
    redlink_definitions::CAST_CALL
        .iter()
        .flat_map(|member| {
            let first = game.first_states(member.class);
            game.following_states([
                first.see,
                first.melee,
                first.missile,
                first.death,
            ])
        })
        .filter_map(move |id| {
            let state = game.state(id)?;
            let sprite = game.sprite(state.sprite)?;
            resources
                .sprite_rotation(sprite, state.frame_letter()?, 1)
                .map(|rotation| rotation.lump)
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
    use redlink_definitions::{GameDefinitions, MapEntry, MapNamingScheme};
    use redlink_engine::CheatAction;
    use redlink_resources::{LumpName, ResourceStore};

    use super::{
        cheat_destination, enter_picture, is_secret_map, map_title_picture,
    };

    #[test]
    fn the_next_map_brings_its_picture_or_keeps_the_last_ones() {
        let lump = |name: &str| LumpName::parse(name).unwrap();
        let [first, second] = ["MAP01", "MAP02"].map(lump);
        let mut game = GameDefinitions::builtin().clone();
        assert_eq!(enter_picture(&game, first, second), None);
        let left = MapEntry {
            exit_picture: Some(lump("LEFT")),
            ..MapEntry::default()
        };
        game.replace_map_entry(first, left);
        assert_eq!(enter_picture(&game, first, second), Some(lump("LEFT")));
        let entered = MapEntry {
            enter_picture: Some(lump("AHEAD")),
            ..MapEntry::default()
        };
        game.replace_map_entry(second, entered);
        assert_eq!(enter_picture(&game, first, second), Some(lump("AHEAD")));
    }

    #[test]
    fn a_wad_can_add_secret_maps_to_those_of_the_original() {
        let lump = |name: &str| LumpName::parse(name).unwrap();
        let mut game = GameDefinitions::builtin().clone();
        let secret = |game: &GameDefinitions| {
            ["E2M9", "MAP31", "MAP07", "E1M1"]
                .map(|it| is_secret_map(game, lump(it)))
        };
        assert_eq!(secret(&game), [true, true, false, false]);
        let entry = MapEntry {
            next: Some(lump("E1M1")),
            next_secret: Some(lump("MAP07")),
            ..MapEntry::default()
        };
        game.replace_map_entry(lump("MAP06"), entry);
        assert_eq!(secret(&game), [true, true, true, false]);
    }

    #[test]
    fn a_title_given_as_text_replaces_the_picture_of_the_original() {
        let map = LumpName::parse("MAP01").unwrap();
        let own = LumpName::parse("ELYSIUM").unwrap();
        let picture = |entry: Option<MapEntry>| {
            let mut game = GameDefinitions::builtin().clone();
            if let Some(entry) = entry {
                game.replace_map_entry(map, entry);
            }
            map_title_picture(&game, map)
        };
        let classic = LumpName::parse("CWILV00").ok();
        assert_eq!(picture(None), classic);
        assert_eq!(picture(Some(MapEntry::default())), classic);
        let text = MapEntry {
            title: Some("Elysium".to_owned()),
            ..MapEntry::default()
        };
        assert_eq!(picture(Some(text.clone())), None);
        let both = MapEntry { title_picture: Some(own), ..text };
        assert_eq!(picture(Some(both)), Some(own));
    }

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
