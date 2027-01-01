use redlink_definitions::{
    Boss, BossAction, Ending, LumpName, MapEntry, MapEpisode, Permission,
    Setting,
};

use super::read::MapEntries;
use crate::ResourceStore;
use crate::tests::wad;

fn lump(name: &str) -> LumpName {
    LumpName::parse(name).unwrap()
}

/// The only entry of a lump, and its problems.
fn entry(keys: &str) -> (MapEntry, Vec<String>) {
    let mut read = MapEntries::read(&format!("map MAP01 {{\n{keys}\n}}"));
    assert_eq!(read.entries.len(), 1);
    let (map, entry) = read.entries.remove(0);
    assert_eq!(map, lump("MAP01"));
    (entry, read.problems.iter().map(ToString::to_string).collect())
}

#[test]
fn every_key_of_an_entry_is_read() {
    let (entry, problems) = entry(
        r#"
        LevelName = "The \"Pit\"" // not = "this"
        label = "1-1"  author = "Somebody"
        levelpic = "title1"
        next = "map00"  nextsecret = "MAP100"
        skytexture = "sky9" /* music = "NO"
        } */
        music = "A_SONG"  exitpic = "EXIT"  enterpic = "ENTER"
        exitanim = "LEFT"  enteranim = "AHEAD"
        partime = 120
        endgame = true  endfinale = "DFINALE"  endpalette = "PAL"  nointermission = TRUE
        intertext = "One,", "",
            "two }"
        intertextsecret = clear
        interbackdrop = "FLAT"  intermusic = "D_STORY"
        bossaction = FatSo, 23, 666
        bossactionednum = 3003, 11, 0
        episode = clear
        episode = "PIC1", "First", "f"
        episode = "PIC2", "Second"
        jumping = disallow  crouching = Allow  freeaim = require
        "#,
    );
    assert_eq!(problems, [""; 0]);
    let episode = |picture, name: &str, key| MapEpisode {
        picture: lump(picture),
        name: name.to_owned(),
        key,
    };
    let expected = MapEntry {
        title: Some("The \"Pit\"".to_owned()),
        label: Some(Setting::Given("1-1".to_owned())),
        author: Some("Somebody".to_owned()),
        title_picture: Some(lump("TITLE1")),
        next: Some(lump("MAP00")),
        next_secret: Some(lump("MAP100")),
        sky: Some(lump("SKY9")),
        music: Some(lump("A_SONG")),
        exit_picture: Some(lump("EXIT")),
        enter_picture: Some(lump("ENTER")),
        exit_animation: Some(lump("LEFT")),
        enter_animation: Some(lump("AHEAD")),
        par_seconds: Some(120),
        ending: Some(Setting::Given(Ending::Classic)),
        finale: Some(lump("DFINALE")),
        ending_palette: Some(lump("PAL")),
        no_intermission: Some(true),
        story: Some(Setting::Given("One,\n\ntwo }".to_owned())),
        secret_story: Some(Setting::Cleared),
        story_backdrop: Some(lump("FLAT")),
        story_music: Some(lump("D_STORY")),
        boss_actions: Some(vec![
            BossAction { boss: Boss::Thing(9), special: 23, tag: 666 },
            BossAction { boss: Boss::EditorNumber(3003), special: 11, tag: 0 },
        ]),
        clears_episodes: true,
        episodes: vec![
            episode("PIC1", "First", Some('f')),
            episode("PIC2", "Second", None),
        ],
        jumping: Some(Permission::Disallow),
        crouching: Some(Permission::Allow),
        free_aim: Some(Permission::Require),
    };
    assert_eq!(entry, expected);
}

#[test]
fn the_last_ending_counts() {
    let ending = |keys| entry(keys).0.ending;
    let picture = Setting::Given(Ending::Picture(lump("CREDIT")));
    assert_eq!(ending("endgame = true endpic = \"CREDIT\""), Some(picture));
    assert_eq!(
        ending("endpic = \"CREDIT\" endcast = true"),
        Some(Setting::Given(Ending::CastCall))
    );
    assert_eq!(
        ending("endbunny = true enddemon = true"),
        Some(Setting::Given(Ending::Demon))
    );
    assert_eq!(
        ending("endpic = \"CREDIT\" endgame = false"),
        Some(Setting::Cleared)
    );
    assert_eq!(ending("music = \"D_E1M1\""), None);
}

#[test]
fn a_wads_own_ending_goes_before_the_others_if_it_can_be_used() {
    let finale = br#"{"type": "finale", "version": "1.0.0", "data": {
        "type": 0, "music": "D_VICTOR", "background": "CREDIT"
    }}"#;
    let map = "map MAP07 { endfinale = \"MYEND\" endcast = true }";
    for (lump, usable) in [(&finale[..], true), (b"{}", false)] {
        let mut store = ResourceStore::new();
        let bytes = wad(&[("UMAPINFO", map.as_bytes()), ("MYEND", lump)]);
        store.mount_wad_bytes("end.wad", bytes).unwrap();
        let entry = store.game_definitions().map_entry("MAP07").unwrap();
        match entry.ending {
            Some(Setting::Given(Ending::Own(own))) => {
                assert!(usable);
                assert_eq!(own.background.as_str(), "CREDIT");
            }
            other => {
                assert!(!usable);
                assert_eq!(other, Some(Setting::Given(Ending::CastCall)));
            }
        }
    }
}

#[test]
fn a_cleared_value_is_not_one_left_out() {
    let label = |keys| entry(keys).0.label;
    assert_eq!(label(""), None);
    assert_eq!(label("label = clear"), Some(Setting::Cleared));
    // In quotes it is a word like any other.
    let given = Setting::Given("clear".to_owned());
    assert_eq!(label("label = \"clear\""), Some(given));
    assert_eq!(entry("next = \"\"").0, MapEntry::default());
}

#[test]
fn clearing_boss_actions_drops_only_those_before_it() {
    let actions = |keys| entry(keys).0.boss_actions;
    assert_eq!(actions(""), None);
    assert_eq!(actions("bossaction = clear"), Some(Vec::new()));
    let boss = Boss::Thing(151);
    let action = BossAction { boss, special: 24_792, tag: 90 };
    let keys = "bossaction = Cyberdemon, 23, 5\n\
                bossaction = clear\n\
                bossaction = Deh_Actor_150, 24792, 90";
    assert_eq!(actions(keys), Some(vec![action]));
    // ID24 gives the number of the same thing's block in a patch.
    assert_eq!(actions("bossaction = 151, 24792, 90"), Some(vec![action]));
    assert_eq!(actions("bossaction = 0, 24792, 90"), None);
    // Its own things have negative numbers.
    let boss = Boss::Thing(0x9000_0005);
    let tyrant = BossAction { boss, ..action };
    let named = actions("bossaction = -1879048187, 24792, 90");
    assert_eq!(named, Some(vec![tyrant]));
    for keys in [
        "bossaction = DEHTHING_Tyrant, 24792, 90",
        "bossaction = dehthing_tyrant, 24792, 90",
        "bossaction = ID24Tyrant, 24792, 90",
    ] {
        assert_eq!(actions(keys), Some(vec![tyrant]), "{keys}");
    }
    assert_eq!(actions("bossaction = DEHTHING_Cyberdemon, 24792, 90"), None);

    let (entry, problems) = entry(
        "bossaction = Nobody, 23, 5\n\
         bossaction = Cyberdemon, 23\n\
         bossactionednum = Cyberdemon, 23, 5",
    );
    assert_eq!(entry.boss_actions, None);
    let needs = "needs a thing, a line special and a tag";
    assert_eq!(
        problems,
        [
            format!("line 2: `bossaction` {needs}"),
            format!("line 3: `bossaction` {needs}"),
            format!("line 4: `bossactionednum` {needs}"),
        ]
    );
}

#[test]
fn a_mistake_costs_only_its_key() {
    let (entry, problems) = entry(
        "partime = \"soon\"\n\
         music = \"D_TOOLONG\"\n\
         endgame = maybe\n\
         gravity = 800\n\
         port_light = 1, { deep = { er = 1 } }\n\
         levelname\n\
         next = \"MAP02\", \"MAP03\"\n\
         jumping = require\n\
         \"stray\"\n\
         author = \"Me\"",
    );
    let expected = MapEntry {
        author: Some("Me".to_owned()),
        jumping: Some(Permission::Require),
        ..MapEntry::default()
    };
    assert_eq!(entry, expected);
    assert_eq!(
        problems,
        [
            "line 2: `partime` needs a number of seconds",
            "line 3: `music` needs a name of up to 8 letters",
            "line 4: `endgame` needs `true` or `false`",
            "line 5: `gravity` is not supported",
            "line 7: `levelname` has no value",
            "line 8: `next` needs a name of up to 8 letters",
            "line 9: the map needs jumping, which Redlink lacks",
            "line 10: unknown text `stray`",
        ]
    );
}

#[test]
fn a_broken_entry_costs_only_itself() {
    let read = MapEntries::read(
        "junk { }\n\
         map MAP01 { music = \"ONE\"\n\
         map TOOLONGNAME { music = \"TWO\" }\n\
         map MAP03 music = \"THREE\" }\n\
         map MAP04 { music = \"FOUR\" }\n\
         map MAP05 { music = \"FIVE",
    );
    let maps: Vec<_> = read
        .entries
        .iter()
        .map(|(map, it)| (map.as_str(), it.music.map(|it| it.to_string())))
        .collect();
    let song = |name: &str| Some(name.to_owned());
    assert_eq!(
        maps,
        [
            ("MAP01", song("ONE")),
            ("MAP04", song("FOUR")),
            ("MAP05", song("FIVE")),
        ]
    );
    let problems: Vec<_> =
        read.problems.iter().map(ToString::to_string).collect();
    assert_eq!(
        problems,
        [
            "line 1: unknown text `junk`",
            "line 2: the entry of MAP01 does not end with a brace",
            "line 3: `TOOLONGNAME` cannot be the name of a map",
            "line 4: unknown text `music`",
            "line 6: the entry of MAP05 does not end with a brace",
        ]
    );
}
