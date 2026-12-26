use serde_json::{Value, from_value, json, to_value};

use super::*;
use crate::LineCrossing;

const LINE: usize = 0;
const LAST_DOOM_SPECIAL: i32 = 141;

/// A sector with a lower and a higher neighbour, with `special` on its first
/// line and `light` as its own special.
fn start(special: i32, light: i32) -> (RuntimeLevel, SectorMovers) {
    let lines = [
        (p(-64., -64.), p(-64., 64.), Some(0), Some(1), 4),
        (p(64., -64.), p(64., 64.), Some(0), Some(2), 4),
    ];
    let bounds = [(64., 224.), (0., 200.), (128., 240.)];
    let mut level = RuntimeLevel::test_level(&bounds, &lines, p(0., 0.));
    if special > LAST_DOOM_SPECIAL {
        level.set_test_profile(CompatibilityProfile::new(
            GameFamily::Doom,
            CompatLevel::Boom,
        ));
    }
    level.set_test_sector_light(1, 96, 0);
    level.set_test_sector_light(0, 200, light);
    level.set_test_sector_tag(0, 5);
    level.set_test_line_tag(LINE, 5);
    level.set_test_line_special(LINE, special);
    level.set_test_start();
    let movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    (level, movers)
}

fn save(level: &RuntimeLevel, movers: &SectorMovers) -> [Value; 2] {
    [to_value(level.save()).unwrap(), to_value(movers).unwrap()]
}

/// Plays `tics`, saves, and checks that the restored level goes on as the
/// played one does.
fn check(special: i32, light: i32, tics: u32) {
    let (mut level, mut movers) = start(special, light);
    movers
        .cross_line(&mut level, LineCrossing { line: LINE, from_front: true });
    run_steps(&mut movers, &mut level, None, tics);

    let [saved_level, saved_movers] = save(&level, &movers);
    let (mut restored, _) = start(special, light);
    restored.restore(from_value(saved_level).unwrap()).unwrap();
    let mut restored_movers: SectorMovers = from_value(saved_movers).unwrap();
    restored_movers.check_restored(&restored).unwrap();

    for tic in 0..300 {
        assert_eq!(
            save(&restored, &restored_movers),
            save(&level, &movers),
            "special {special}, light {light}, {tic} tics after {tics}"
        );
        run_steps(&mut movers, &mut level, None, 1);
        run_steps(&mut restored_movers, &mut restored, None, 1);
    }
}

/// Whether crossing the line changes anything `special` alone would not.
fn acts(special: i32) -> bool {
    let (mut level, mut movers) = start(special, 0);
    let crossing = LineCrossing { line: LINE, from_front: true };
    movers.cross_line(&mut level, crossing);
    run_steps(&mut movers, &mut level, None, 2);
    let (mut idle, mut idle_movers) = start(special, 0);
    run_steps(&mut idle_movers, &mut idle, None, 2);
    save(&level, &movers) != save(&idle, &idle_movers)
}

#[test]
fn restored_movers_go_on_the_same() {
    // Doors, lifts, a perpetual platform, crushers, ceilings, floors that
    // copy flats and specials, stairs, a strobe a line starts, and Boom's
    // toggles, elevators and stairs, the last of which change their line and
    // stay locked.
    for special in [2, 3, 4, 16, 86, 10, 88, 53, 87, 6, 25, 141, 40, 44] {
        assert!(acts(special), "special {special} does nothing here");
        for tics in [0, 1, 40, 170] {
            check(special, 0, tics);
        }
    }
    for special in
        [5, 8, 19, 22, 30, 36, 37, 56, 58, 59, 100, 17, 212, 227, 0x3301]
    {
        assert!(acts(special), "special {special} does nothing here");
        for tics in [0, 1, 40, 170] {
            check(special, 0, tics);
        }
    }
}

#[test]
fn restored_lights_go_on_the_same() {
    for light in [1, 2, 3, 8, 10, 12, 13, 14, 17] {
        for tics in [1, 100] {
            check(0, light, tics);
        }
    }
}

#[test]
fn restored_scrollers_go_on_the_same() {
    for special in [214, 217, 246, 248, 250, 253, 254] {
        for tics in [0, 1, 40] {
            check(special, 0, tics);
        }
    }
}

#[test]
fn a_restored_switch_changes_back_on_time() {
    let mut level = corridor(0., p(-40., 0.), &[]);
    level.set_test_sector_tag(DOOR, 5);
    let mut body = facing_switch(&mut level, 63, 5);
    level.set_test_start();
    let mut movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    movers.use_line(&mut level, &mut body);
    run_steps(&mut movers, &mut level, None, 20);
    let mut restored: SectorMovers =
        from_value(to_value(&movers).unwrap()).unwrap();
    restored.check_restored(&level).unwrap();
    run_steps(&mut restored, &mut level, None, 14);
    assert!(restored.switch_toggled(WEST_WALL));
    run_steps(&mut restored, &mut level, None, 1);
    assert!(!restored.switch_toggled(WEST_WALL));
}

#[test]
fn a_used_up_line_stays_used_up_and_a_found_secret_found() {
    let (mut level, mut movers) = start(10, 9);
    movers
        .cross_line(&mut level, LineCrossing { line: LINE, from_front: true });
    let sector = level.sector_id(0).unwrap();
    level.find_secret(sector);
    let (mut restored, _) = start(10, 9);
    let [saved, _] = save(&level, &movers);
    restored.restore(from_value(saved).unwrap()).unwrap();
    assert!(!restored.line(LINE).unwrap().special.is_special());
    assert!(!restored.sector(sector).unwrap().special.secret);
    assert_eq!(restored.secret_totals(), (1, 1));
}

#[test]
fn movers_and_sectors_the_map_lacks_are_refused() {
    let (mut level, mut movers) = start(10, 1);
    movers
        .cross_line(&mut level, LineCrossing { line: LINE, from_front: true });
    let [saved_level, saved_movers] = save(&level, &movers);
    let refused = |field: &str, value: Value| {
        let mut bad = saved_movers.clone();
        *bad.pointer_mut(field).unwrap() = value;
        let movers: SectorMovers = from_value(bad).unwrap();
        movers.check_restored(&level).unwrap_err()
    };
    let platform = saved_movers.pointer("/platforms/0").unwrap();
    let sector = RestoreError::NotInMap { kind: "sector", index: 7 };
    assert_eq!(refused("/platforms", json!({ "7": platform })), sector);
    assert_eq!(refused("/lights/lights/0/sector", json!(7)), sector);
    let line = RestoreError::NotInMap { kind: "line", index: 9 };
    assert_eq!(refused("/switches/toggled", json!([9])), line);

    let refused = |field: &str, value: Value| {
        let mut bad = saved_level.clone();
        *bad.pointer_mut(field).unwrap() = value;
        start(10, 1).0.restore(from_value(bad).unwrap()).unwrap_err()
    };
    assert_eq!(refused("/changed_lines", json!([[9, 0]])), line);
    let count = RestoreError::SectorCount { saved: 0, map: 3 };
    assert_eq!(refused("/sectors", json!([])), count);
}
