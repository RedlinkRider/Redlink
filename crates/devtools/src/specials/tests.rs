use redlink_engine::CompatLevel;

use super::*;

#[path = "../../../engine/tests/support/room.rs"]
#[expect(dead_code, reason = "the room also serves tests that need a player")]
mod room;

/// The engine's test room with a line that selects the room by its tag, and
/// a wall that carries a special no compatibility level knows.
fn tagged_room() -> (RuntimeLevel, Vec<MapSidedef>) {
    let mut map = room::map();
    map.linedefs[0].special = 5;
    map.linedefs[0].tag = 3;
    map.linedefs[1].special = 9999;
    map.sectors[0].tag = 3;
    map.sidedefs[0].upper = LumpName::parse("SUPPORT2").ok();
    let profile = RuntimeLevel::start_profile(&map, CompatLevel::Doom19);
    let level = RuntimeLevel::start(
        &map,
        profile,
        &|_| None,
        &[],
        LevelOptions::default(),
        None,
    )
    .unwrap();
    (level, map.sidedefs)
}

fn lines_with(numbers: &[i32]) -> String {
    let (level, sides) = tagged_room();
    let mut output = Vec::new();
    write_lines("MAP01", &level, &sides, numbers, &mut output).unwrap();
    String::from_utf8(output).unwrap()
}

#[test]
fn every_number_is_counted_with_its_meaning() {
    let (level, _) = tagged_room();
    let mut output = Vec::new();
    write_counts("MAP01", &level, &mut output).unwrap();
    let report = String::from_utf8(output).unwrap();
    let rows: Vec<Vec<&str>> =
        report.lines().map(|row| row.split('\t').collect()).collect();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0][..3], ["MAP01", "1", "1"]);
    assert!(rows[0][4].starts_with("Door"));
    assert_eq!(rows[1][..4], ["MAP01", "5", "1", "Walk once player"]);
    assert_eq!(rows[2], ["MAP01", "9999", "1", "-", "Unknown"]);
}

#[test]
fn a_line_is_listed_with_the_sectors_its_tag_selects() {
    assert_eq!(
        lines_with(&[5]),
        "MAP01\tline 0\t5\t3\t-128,-128\t-128,128\t256.0\t0\t-\t0,0\t\
         SUPPORT2\t-\t-\n\
         MAP01\t  sector 0\t0\t128\t160\t0\t-,-\t0,0\n"
    );
    assert_eq!(lines_with(&[6]), "");
}

#[test]
fn nobody_stands_in_a_closed_door() {
    let (level, _) = tagged_room();
    let borders = sector_borders(&level);
    let door = level.line(2).unwrap().back.unwrap();
    assert!(sector_row(&level, door, &borders).ends_with("\t-"));
}
