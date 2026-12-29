use std::path::PathBuf;

use redlink_definitions::{CompatLevel, CompatOption, GameMission};

use super::*;

/// A folder of WADs for one test, removed after it.
struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Self {
        let name = format!("redlink-launch-{test}-{}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A main game, told by its file name, whose lump `WHO` holds `who`.
fn iwad(who: &str) -> Vec<u8> {
    let mut bytes = wad(&[("WHO", who.as_bytes())]);
    bytes[..4].copy_from_slice(b"IWAD");
    bytes
}

fn conf(data: &str) -> Vec<u8> {
    let lump = format!(
        r#"{{"type": "gameconf", "version": "1.0.0", "metadata": {{}},
        "data": {{{data}}}}}"#
    );
    wad(&[("GAMECONF", lump.as_bytes())])
}

fn mounted(store: &ResourceStore) -> Vec<&str> {
    store.mounted_wads().map(|it| it.file_name).collect()
}

#[test]
fn a_wad_brings_its_main_game_and_the_wads_it_needs() {
    let folder = Folder::new("brings");
    let start = folder.write("plutonia.wad", &iwad("plutonia"));
    // Beside the WAD that names it, in other letters.
    folder.write("mods/DOOM2.WAD", &iwad("doom2"));
    folder.write("mods/Second.wad", &conf(r#""pwads": ["third.wad"]"#));
    folder.write("mods/third.wad", &wad(&[]));
    // Beside the player's main game.
    folder.write("first.wad", &wad(&[]));
    let plain = folder.write("plain.wad", &wad(&[]));
    let main = folder.write(
        "mods/main.wad",
        &conf(
            r#""title": "Main", "iwad": "doom2.wad",
            "pwads": ["first.wad", "missing.wad", "second.wad", "plain.wad"]"#,
        ),
    );
    let (store, profile) =
        ResourceStore::mount_game(&start, &[&main, &plain]).unwrap();
    assert_eq!(profile.mission, GameMission::DoomII);
    // The WADs a needed WAD asks for in turn stay out, and the player's own
    // choice keeps its place.
    assert_eq!(
        mounted(&store),
        ["DOOM2.WAD", "first.wad", "Second.wad", "main.wad", "plain.wad"]
    );
    assert_eq!(store.game_conf().title.as_deref(), Some("Main"));
}

#[test]
fn the_players_main_game_stays_if_the_named_one_is_missing_or_the_same() {
    let folder = Folder::new("stays");
    let start = folder.write("games/Doom2.wad", &iwad("chosen"));
    folder.write("doom2.wad", &iwad("other"));
    folder.write("notes.wad", &wad(&[]));
    for (named, file) in
        [("doom2.wad", "a.wad"), ("tnt.wad", "b.wad"), ("notes.wad", "c.wad")]
    {
        let data = format!(r#""iwad": "{named}""#);
        let file = folder.write(file, &conf(&data));
        let (store, _) = ResourceStore::mount_game(&start, &[file]).unwrap();
        let who = LumpName::parse("WHO").unwrap();
        let id = store.find(Namespace::Global, who).unwrap();
        assert_eq!(store.bytes(id).unwrap(), b"chosen", "{named}");
    }
}

#[test]
fn id24s_shared_file_lies_under_the_main_game_which_stays_the_base() {
    let folder = Folder::new("shared");
    let start = folder.write("doom2.wad", &iwad("doom2"));
    let main = folder.write("main.wad", &conf(r#""executable": "id24""#));
    let older = folder.write("older.wad", &conf(r#""executable": "mbf21""#));
    // Freedoom marks its file as a main game.
    let free = folder.write("fd24res.wad", &iwad("free"));
    let load = |files: &[&PathBuf]| {
        ResourceStore::mount_game(&start, files).unwrap().0
    };

    let store = load(&[&main]);
    assert_eq!(mounted(&store), ["fd24res.wad", "doom2.wad", "main.wad"]);
    let profile = store.base_iwad_profile().unwrap();
    assert_eq!(profile.mission, GameMission::DoomII);
    let who = LumpName::parse("WHO").unwrap();
    let id = store.find(Namespace::Global, who).unwrap();
    assert_eq!(store.bytes(id).unwrap(), b"doom2");

    // It is left out if no WAD needs it, or if the player names it.
    assert_eq!(mounted(&load(&[&older])), ["doom2.wad", "older.wad"]);
    assert_eq!(
        mounted(&load(&[&main, &free])),
        ["doom2.wad", "main.wad", "fd24res.wad"]
    );
    folder.write("ID24RES.WAD", &wad(&[]));
    assert_eq!(mounted(&load(&[&main]))[0], "ID24RES.WAD");
}

#[test]
fn gameconf_gives_the_level_and_options_of_every_add_on() {
    let map = |name, rest: &[(&str, &[u8])]| {
        let parts = ["THINGS", "LINEDEFS", "SIDEDEFS", "VERTEXES", "SECTORS"];
        let mut lumps = vec![(name, &b""[..])];
        lumps.extend(parts.map(|it| (it, &b""[..])));
        lumps.extend_from_slice(rest);
        wad(&lumps)
    };
    let conf: &[u8] = br#"{"type": "gameconf", "version": "1.0.0", "data": {
        "executable": "id24", "options": "comp_vile 1\ncomp_pain 1"}}"#;
    let folder = Folder::new("level");
    let mut base = map("MAP01", &[]);
    base[..4].copy_from_slice(b"IWAD");
    let start = folder.write("doom2.wad", &base);
    let files = [
        ("a.wad", map("MAP02", &[("GAMECONF", conf), ("COMPLVL", b"mbf")])),
        ("b.wad", map("MAP03", &[("OPTIONS", b"comp_pain 0")])),
        ("c.wad", map("MAP04", &[("COMPLVL", b"boom")])),
    ]
    .map(|(name, bytes)| folder.write(name, &bytes));
    let (store, _) = ResourceStore::mount_game(&start, &files).unwrap();
    let marker = |name| store.find_map(LumpName::parse(name).unwrap()).unwrap();
    let vile = CompatOption::from_name("comp_vile").unwrap();
    let found = ["MAP01", "MAP02", "MAP03", "MAP04"].map(|name| {
        let options = store.compat_options(marker(name));
        let level = store.compat_level(marker(name));
        (level, options.get(vile), options.get(CompatOption::Pain))
    });
    assert_eq!(
        found,
        [
            (CompatLevel::Doom19, None, None),
            (CompatLevel::Id24, Some(true), Some(true)),
            (CompatLevel::Id24, Some(true), Some(false)),
            (CompatLevel::Boom, Some(true), Some(true)),
        ]
    );
}
