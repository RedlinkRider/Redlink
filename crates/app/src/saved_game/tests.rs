use std::collections::BTreeSet;
use std::path::PathBuf;

use redlink_engine::PlayerCommand;
use serde_json::{Value, json};

use super::*;
use crate::session::{LevelSong, Progress, SavedSession};

mod room {
    include!("../../../engine/tests/support/room.rs");
}

const SAMPLE: &str = include_str!("../testdata/save.json");

/// A folder of its own for one test, removed again at the end.
struct TestFolder(SaveFolder);

impl TestFolder {
    fn new(name: &str) -> Self {
        let name = format!("redlink-{name}-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        let folder = SaveFolder::locate(Some(path), None).unwrap();
        Self(folder)
    }

    /// Quicksaves a game made at `saved_at`.
    fn save(&self, saved_at: u64, slots: u8) {
        self.0.quicksave(&game(saved_at), slots).unwrap();
    }

    /// When each quicksave was made, by slot.
    fn times(&self) -> Vec<u64> {
        (0..MAX_QUICKSAVE_SLOTS)
            .map(|slot| self.0.quicksave_path(slot))
            .filter(|path| path.exists())
            .map(|path| saved_at(&path))
            .collect()
    }

    fn newest(&self) -> Option<u64> {
        let path = self.0.newest_quicksave()?;
        Some(SavedGame::read(&path).unwrap().saved_at)
    }
}

impl Drop for TestFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0.path);
    }
}

fn game(saved_at: u64) -> SavedGame {
    SavedGame { saved_at, ..SavedGame::parse(SAMPLE.as_bytes()).unwrap() }
}

/// A fight in the small room: the door opens, the imp is awake and hit.
fn fight() -> SavedGame {
    let mut world = room::world().unwrap();
    world.body_mut().give_all_weapons(true);
    world.use_line_from_front(2);
    for tic in 0..40 {
        world.body_mut().hold_attack(true);
        let yaw = if tic < 20 { std::f64::consts::PI / 20.0 } else { 0.0 };
        let command =
            PlayerCommand { yaw_delta_radians: yaw, ..Default::default() };
        world.tick(command, false);
    }
    let map = SavedMap {
        name: LumpName::parse("MAP01").unwrap(),
        checksum: "0123456789abcdef0123456789abcdef".to_owned(),
        wads: vec![SavedWad {
            file_name: "room.wad".to_owned(),
            md5: "fedcba9876543210fedcba9876543210".to_owned(),
        }],
    };
    let play = SavedPlay {
        session: SavedSession {
            progress: Progress { did_secret: true, ..Progress::default() },
            view_pitch: 0.25,
            mapped_lines: vec![0, 2, 3],
            song: None,
        },
        world: world.save(),
    };
    SavedGame { saved_at: 1_800_000_000_000, ..SavedGame::new(map, play) }
}

/// Fails when the layout of a save changes. Then raise `FORMAT` and run this
/// test with `REDLINK_RECORD` set, which writes a new sample.
#[test]
fn the_layout_is_the_one_of_this_format() {
    if std::env::var_os("REDLINK_RECORD").is_some() {
        let path =
            concat!(env!("CARGO_MANIFEST_DIR"), "/src/testdata/save.json");
        std::fs::write(path, serde_json::to_vec(&fight()).unwrap()).unwrap();
        return;
    }
    let sample = SavedGame::parse(SAMPLE.as_bytes()).unwrap();
    // Compared as text: a field the sample lacks shows up too.
    assert_eq!(serde_json::to_string(&sample).unwrap(), SAMPLE.trim_end());
    let mut world = room::world().unwrap();
    world.restore(sample.play.world).unwrap();
    assert_eq!(world.movers().level_tics(), 40);
}

#[test]
fn a_song_that_a_line_chose_is_saved() {
    let lump = LumpName::parse("D_SONG").unwrap();
    let song = Some(LevelSong { lump, looping: false });
    let mut game = game(0);
    assert_eq!(game.play.session.song, None);
    game.play.session.song = song;
    let text = serde_json::to_string(&game).unwrap();
    let loaded = SavedGame::parse(text.as_bytes()).unwrap();
    assert_eq!(loaded.play.session.song, song);
}

#[test]
fn the_maps_finished_before_are_saved() {
    // A save made before Redlink remembered them has none.
    let mut game = SavedGame::parse(SAMPLE.as_bytes()).unwrap();
    assert!(game.play.session.progress.did_secret);
    assert!(game.play.session.progress.finished_maps.is_empty());
    let maps: BTreeSet<_> =
        ["E1M1", "E1M9"].map(|it| LumpName::parse(it).unwrap()).into();
    game.play.session.progress.finished_maps = maps.clone();
    let text = serde_json::to_string(&game).unwrap();
    let loaded = SavedGame::parse(text.as_bytes()).unwrap();
    assert_eq!(loaded.play.session.progress.finished_maps, maps);
}

#[test]
fn damaged_saves_are_refused() {
    for end in (0..SAMPLE.trim_end().len()).step_by(97) {
        let error = SavedGame::parse(&SAMPLE.as_bytes()[..end]).unwrap_err();
        assert!(matches!(error, SavedGameError::Damaged(_)), "cut at {end}");
    }
    let changed = |change: fn(&mut Value)| {
        let mut file: Value = serde_json::from_str(SAMPLE).unwrap();
        change(&mut file);
        SavedGame::parse(file.to_string().as_bytes()).unwrap_err()
    };
    let unknown = changed(|file| {
        let text = file.to_string().replace("\"DoomImp\"", "\"Impostor\"");
        *file = serde_json::from_str(&text).unwrap();
    });
    assert!(matches!(unknown, SavedGameError::Damaged(_)));
    let negative =
        changed(|file| file["play"]["session"]["mapped_lines"] = json!([-1]));
    assert!(matches!(negative, SavedGameError::Damaged(_)));
    // Another format is named, whatever else the file holds.
    let other = changed(|file| *file = json!({ "format": 7, "new": true }));
    assert!(matches!(other, SavedGameError::OtherFormat(7)));
}

#[test]
fn quicksaves_take_a_free_slot_then_replace_the_oldest() {
    let folder = TestFolder::new("rotation");
    assert_eq!(folder.newest(), None);
    for time in [10, 20, 30] {
        folder.save(time, 3);
    }
    assert_eq!(folder.times(), [10, 20, 30]);
    folder.save(40, 3);
    folder.save(50, 3);
    assert_eq!(folder.times(), [40, 50, 30]);
    assert_eq!(folder.newest(), Some(50));
}

#[test]
fn quicksaves_above_the_number_of_slots_stay_and_can_be_the_newest() {
    let folder = TestFolder::new("fewer-slots");
    for time in [10, 20, 30] {
        folder.save(time, 3);
    }
    folder.save(25, 1);
    assert_eq!(folder.times(), [25, 20, 30]);
    assert_eq!(folder.newest(), Some(30));
    folder.save(40, 1);
    assert_eq!(folder.times(), [40, 20, 30]);
    assert_eq!(folder.newest(), Some(40));
}

#[test]
fn an_unreadable_quicksave_is_replaced_first_and_never_the_newest() {
    let folder = TestFolder::new("unreadable");
    folder.save(10, 2);
    folder.save(20, 2);
    std::fs::write(folder.0.quicksave_path(1), "cut sho").unwrap();
    assert_eq!(folder.newest(), Some(10));
    folder.save(30, 2);
    assert_eq!(folder.times(), [10, 30]);
}

#[test]
fn a_failed_write_keeps_the_quicksave() {
    let folder = TestFolder::new("failed-write");
    folder.save(10, 1);
    // A folder where the new file goes first makes the write fail.
    let partial = folder.0.path.join("quicksave0.json.partial");
    std::fs::create_dir(&partial).unwrap();
    let error = folder.0.quicksave(&game(20), 1).unwrap_err();
    assert!(matches!(error, SavedGameError::File(_)));
    assert_eq!(folder.times(), [10]);
}

#[test]
fn saves_lie_beside_the_configuration_unless_a_folder_is_named() {
    let config = ConfigFile::locate(Some(PathBuf::from("/games/red.cfg")));
    let folder = |save_dir: Option<&str>, config| {
        SaveFolder::locate(save_dir.map(PathBuf::from), config)
            .map(|folder| folder.path)
    };
    let beside = Some(PathBuf::from("/games/saves"));
    assert_eq!(folder(None, config.as_ref()), beside);
    let named = Some(PathBuf::from("/tmp/named"));
    assert_eq!(folder(Some("/tmp/named"), config.as_ref()), named);
    assert_eq!(folder(None, None), None);
}

/// A WAD holding MAP01 with one thing of `type_id`.
fn wad(type_id: i16) -> Vec<u8> {
    let mut thing = [0; 10];
    thing[6..8].copy_from_slice(&type_id.to_le_bytes());
    let mut sector = [0; 26];
    sector[4..10].copy_from_slice(b"FLOOR0");
    let lumps: [(&[u8], &[u8]); 9] = [
        (b"MAP01", &[]),
        (b"THINGS", &thing),
        (b"LINEDEFS", &[]),
        (b"SIDEDEFS", &[]),
        (b"VERTEXES", &[]),
        (b"SEGS", &[]),
        (b"SSECTORS", &[]),
        (b"NODES", &[]),
        (b"SECTORS", &sector),
    ];
    let (mut data, mut directory) = (Vec::new(), Vec::new());
    for (name, bytes) in lumps {
        directory.extend((12 + data.len() as u32).to_le_bytes());
        directory.extend((bytes.len() as u32).to_le_bytes());
        let mut padded = [0; 8];
        padded[..name.len()].copy_from_slice(name);
        directory.extend(padded);
        data.extend(bytes);
    }
    let start = 12 + data.len() as u32;
    [b"PWAD", &9_u32.to_le_bytes(), &start.to_le_bytes(), &*data, &*directory]
        .concat()
}

#[test]
fn a_save_tells_a_changed_map_from_changed_files() {
    let mounted = |files: &[(&str, Vec<u8>)]| {
        let mut resources = ResourceStore::new();
        for (name, bytes) in files {
            resources.mount_wad_bytes(*name, bytes.clone()).unwrap();
        }
        resources
    };
    let name = LumpName::parse("MAP01").unwrap();
    let music = [&b"PWAD"[..], &[0; 4], &12_i32.to_le_bytes()].concat();
    let saved =
        SavedMap::identify(&mounted(&[("a.wad", wad(1))]), name).unwrap();
    let with = |files: &[_]| saved.compare(&mounted(files));
    assert_eq!(with(&[("a.wad", wad(1))]), MapMatch::Same);
    let added = [("a.wad", wad(1)), ("music.wad", music)];
    assert_eq!(with(&added), MapMatch::OtherWads);
    assert_eq!(with(&[("a.wad", wad(2))]), MapMatch::OtherMap);
    assert_eq!(with(&[]), MapMatch::OtherMap);
}

#[test]
fn a_question_names_the_map_and_age_of_the_quicksave() {
    let map = LumpName::parse("MAP07").unwrap();
    let minute = 60_000;
    for (minutes, text) in [
        (0, "MAP07, just now"),
        (59, "MAP07, 59 min ago"),
        (60, "MAP07, 1 h ago"),
        (24 * 60, "MAP07, 1 day ago"),
        (49 * 60, "MAP07, 2 days ago"),
    ] {
        assert_eq!(describe(map, now() - minutes * minute), text);
    }
    // A clock set back does not make a save older than time.
    assert_eq!(describe(map, now() + 5 * minute), "MAP07, just now");
    let saved = game(now() - 120 * minute);
    assert_eq!(saved.description(), "MAP01, 2 h ago");

    let folder = TestFolder::new("replaced");
    assert_eq!(folder.0.replaced_quicksave(1), None);
    folder.save(now() - 5 * minute, 1);
    let replaced = Some("MAP01, 5 min ago".to_owned());
    assert_eq!(folder.0.replaced_quicksave(1), replaced);
    assert_eq!(folder.0.replaced_quicksave(2), None);
    std::fs::write(folder.0.quicksave_path(0), "cut sho").unwrap();
    let file = Some("quicksave0.json".to_owned());
    assert_eq!(folder.0.replaced_quicksave(1), file);
}

#[test]
fn a_long_list_of_wads_fits_the_screen() {
    let wad = |number| SavedWad {
        file_name: format!("{number}{}", "W".repeat(40)),
        md5: String::new(),
    };
    let map = |count| SavedMap {
        name: LumpName::parse("MAP01").unwrap(),
        checksum: String::new(),
        wads: (0..count).map(wad).collect(),
    };
    assert_eq!(map(6).wad_names().len(), 6);
    let names = map(9).wad_names();
    assert_eq!(names.len(), 7);
    assert_eq!(names[6], "and 3 more");
    assert!(names.iter().all(|name| name.len() <= 30));
    let text = redlink_definitions::menu_text::changed_map_message(&names);
    // 200 rows hold 25 lines of the font's 8.
    assert!(text.lines().count() <= 20, "{}", text.lines().count());
}
