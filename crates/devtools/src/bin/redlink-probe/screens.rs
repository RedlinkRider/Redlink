//! What runs between and around levels: cheat input, intermissions and
//! finales.

use std::fmt::Write as _;

use redlink_definitions::GameDefinitions;
use redlink_engine::{
    CheatInput, ExitKind, FinalePage, Intermission, IntermissionInput,
    IntermissionPage, LevelOptions, MapExitRoute,
};
use redlink_resources::LumpName;

use super::digest::Digest;
use super::{Game, Probe};
use redlink_devtools::DevToolError;

/// Typed cheats, with near misses and mixed input.
const CHEATS: [&str; 22] = [
    "iddqd",
    "idkfa",
    "idfa",
    "idclip",
    "idspispopd",
    "idchoppers",
    "idmypos",
    "idbeholdv",
    "idbeholds",
    "idbeholdi",
    "idbeholdr",
    "idbeholda",
    "idbeholdl",
    "idbehold",
    "idclev15",
    "idclev3x",
    "idmus21",
    "iddt",
    "ididdqd",
    "xxidkfa",
    "id dqd",
    "IDDQD",
];

/// Maps whose exits lead to every kind of intermission and finale.
const INTERMISSION_MAPS: [(&str, [&str; 8]); 2] = [
    (
        "freedoom1.wad",
        ["E1M1", "E1M3", "E1M8", "E1M9", "E2M8", "E3M8", "E4M8", "E4M2"],
    ),
    (
        "freedoom2.wad",
        [
            "MAP01", "MAP06", "MAP11", "MAP15", "MAP20", "MAP30", "MAP31",
            "MAP32",
        ],
    ),
];

/// Intermission tics a run lasts.
const INTERMISSION_TICS: u32 = 6000;

pub(super) fn cheats() -> String {
    let game = GameDefinitions::builtin();
    let mut text = String::new();
    for typed in CHEATS {
        let mut input = CheatInput::default();
        let actions: Vec<_> =
            typed.chars().filter_map(|key| input.push(key, game)).collect();
        let _ = writeln!(text, "{typed} {actions:?}");
    }
    text
}

/// Each map's normal and secret exit, with a key pressed every 3, 37 and
/// 400 tics, digested every tic.
pub(super) fn intermissions(probe: &Probe) -> Result<String, DevToolError> {
    let mut text = String::new();
    for (wad, maps) in INTERMISSION_MAPS {
        let game = Game::mount(probe, wad)?;
        for (index, name) in (0u32..).zip(maps) {
            let Ok(map) = LumpName::parse(name) else { continue };
            let Ok(loaded) = game.load(map, LevelOptions::default()) else {
                continue;
            };
            let entry = loaded.level.definitions().map_entry(name);
            for exit in [ExitKind::Normal, ExitKind::Secret] {
                let route =
                    MapExitRoute::new(game.scheme, map, entry, exit, |next| {
                        game.store.find_map(next).is_some()
                    });
                for presses in [3, 37, 400] {
                    let mut intermission =
                        Intermission::new(&IntermissionInput {
                            map,
                            naming_scheme: game.scheme,
                            mission: game.mission,
                            route,
                            level: &loaded.level,
                            level_tics: 35 * 61 + index * 1000,
                            did_secret: presses == 37,
                        });
                    let digest = run(&mut intermission, presses);
                    let _ = writeln!(
                        text,
                        "{wad} {name} {exit:?} {presses} {route:?} {:016x}",
                        digest.value()
                    );
                }
            }
        }
    }
    Ok(text)
}

/// Advances `intermission` tic by tic, pressing a key every `presses`
/// tics, and digests what each tic shows.
fn run(intermission: &mut Intermission, presses: u32) -> Digest {
    let mut digest = Digest::new();
    for tic in 0..INTERMISSION_TICS {
        let outcome =
            intermission.advance(1.0 / 35.0, tic % presses == presses - 1);
        digest.debug(&outcome);
        match intermission.page() {
            IntermissionPage::Stats(stats) => {
                digest.text("stats");
                for row in 0..4 {
                    digest.debug(&stats.percent(row));
                }
                digest.debug(&stats.seconds());
                digest.debug(&stats.par_seconds());
            }
            IntermissionPage::NextLocation { destination, pointer_on } => {
                digest.debug(&destination);
                digest.flag(pointer_on);
            }
            IntermissionPage::Finale(page) => match page {
                FinalePage::Text(text) => digest.text(text),
                FinalePage::Art => digest.text("art"),
                FinalePage::BunnyScroll(offset) => {
                    digest.number(u64::from(offset));
                }
                FinalePage::Cast(call) => {
                    digest.text(call.name());
                    digest.debug(&call.sprite_frame());
                }
                FinalePage::OwnCast(name, frame) => {
                    digest.text(name);
                    digest.debug(frame);
                }
                FinalePage::TheEnd => digest.text("end"),
            },
        }
        if let Some(map) = intermission.episode_map() {
            digest.debug(&map.finished_spots().collect::<Vec<_>>());
            digest.debug(&map.entered_spot());
        }
    }
    digest
}
