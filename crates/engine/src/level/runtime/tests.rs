mod support;

use super::*;
use crate::{LevelLoadError, LevelOptions};
use redlink_resources::{LumpName, ResourceStore};

const PLAYER_RADIUS: f64 = 16.0;
const BLOCKING_LINE: u32 = 0x0001;

fn point_segment_distance(
    point: MapPoint,
    start: MapPoint,
    end: MapPoint,
) -> f64 {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let length_squared = dx * dx + dy * dy;
    if length_squared == 0.0 {
        return ((point.x - start.x).powi(2) + (point.y - start.y).powi(2))
            .sqrt();
    }
    let amount = (((point.x - start.x) * dx + (point.y - start.y) * dy)
        / length_squared)
        .clamp(0.0, 1.0);
    let nearest_x = start.x + dx * amount;
    let nearest_y = start.y + dy * amount;
    ((point.x - nearest_x).powi(2) + (point.y - nearest_y).powi(2)).sqrt()
}

fn collision_oracle<'a>(
    level: &RuntimeLevel,
    point: MapPoint,
    lines: impl Iterator<Item = &'a RuntimeLine>,
) -> Option<(f64, f64)> {
    let base = level.sectors.first()?;
    let mut floor = base.floor_height;
    let mut ceiling = base.ceiling_height;
    for line in lines {
        if point_segment_distance(point, line.start, line.end) > PLAYER_RADIUS {
            continue;
        }
        let (Some(front), Some(back)) = (line.front, line.back) else {
            return None;
        };
        if line.flags & BLOCKING_LINE != 0 {
            return None;
        }
        let (Some(front), Some(back)) =
            (level.sector(front), level.sector(back))
        else {
            return None;
        };
        floor = floor.max(front.floor_height.max(back.floor_height));
        ceiling = ceiling.min(front.ceiling_height.min(back.ceiling_height));
    }
    Some((floor, ceiling))
}

fn assert_grid_matches_oracle(level: &RuntimeLevel, point: MapPoint) {
    let indexed = collision_oracle(
        level,
        point,
        level
            .line_candidates(
                MapPoint {
                    x: point.x - PLAYER_RADIUS,
                    y: point.y - PLAYER_RADIUS,
                },
                MapPoint {
                    x: point.x + PLAYER_RADIUS,
                    y: point.y + PLAYER_RADIUS,
                },
            )
            .into_iter()
            .map(|index| level.line(index).unwrap()),
    );
    assert_eq!(
        indexed,
        collision_oracle(level, point, level.lines()),
        "indexed collision candidates diverged from the all-linedef oracle at {point:?}"
    );
}

fn level() -> RuntimeLevel {
    let sectors =
        vec![RuntimeSector::new(0.0, 128.0), RuntimeSector::new(24.0, 128.0)];
    RuntimeLevel {
        initial_lines: vec![],
        lines: vec![],
        line_grid: super::spatial::CellGrid::new(),
        overflow_lines: vec![],
        thing_grid: super::spatial::CellGrid::new(),
        overflow_blocking_things: vec![],
        initial_sectors: sectors.clone(),
        sectors,
        subsector_sectors: vec![RuntimeSectorId(0), RuntimeSectorId(1)],
        seg_lines: vec![],
        subsector_segs: vec![],
        nodes: vec![RuntimeNode {
            origin: MapPoint { x: 0.0, y: 0.0 },
            direction: MapPoint { x: 0.0, y: 1.0 },
            right: MapNodeChild::Subsector(0),
            left: MapNodeChild::Subsector(1),
        }],
        things: vec![],
        actors: super::ActorArena::new(MapPoint { x: 0.0, y: 0.0 }, (8, 8)),
        skill: SkillLevel::default(),
        monsters_enabled: true,
        fast: false,
        respawn: false,
        thing_collision_enabled: false,
        collected_things: BTreeSet::new(),
        thing_pickup_revision: 0,
        source_map: None,
        teleport_destinations: BTreeMap::new(),
        keys: Vec::new(),
        initial_keys: Vec::new(),
        player_starts: [
            Some(PlayerStart {
                position: MapPoint { x: 1.0, y: 0.0 },
                height: 0.0,
                angle_degrees: 0,
                sector: RuntimeSectorId(0),
            }),
            None,
            None,
            None,
        ],
        profile: CompatibilityProfile::DEFAULT,
        random: crate::random::GameplayRandom::new_game(),
        reject: Vec::new(),
        monster_line_uses: Vec::new(),
        monster_line_crossings: Vec::new(),
        player_hits: Vec::new(),
        shot_lines: Vec::new(),
        monster_shot_lines: Vec::new(),
        kills: 0,
        blockmap_origin: MapPoint { x: 0.0, y: 0.0 },
        map30: false,
        found_secrets: 0,
        level_tics: 0,
        player_angle_degrees: 0.0,
        player_shadow: false,
        ghost_monsters: true,
        missing_weapons: &[],
        boss_deaths: &[],
        boss_death_effects: Vec::new(),
        step_ids: Vec::new(),
        brain_targets: Vec::new(),
        brain_target_next: 0,
        brain_spit_toggle: false,
    }
}

fn one_sector_map_wad() -> Vec<u8> {
    one_sector_map_wad_with_things(&[
        (32, 16, 0, 1, 7),
        (48, 16, 180, 0xFEDC, 0xA55A),
    ])
}

/// Things are `(x, y, angle, type, flags)`.
fn one_sector_map_wad_with_things(
    placements: &[(i16, i16, u16, u16, u16)],
) -> Vec<u8> {
    let mut things = Vec::new();
    for &(x, y, angle, type_id, flags) in placements {
        things.extend_from_slice(&x.to_le_bytes());
        things.extend_from_slice(&y.to_le_bytes());
        things.extend_from_slice(&angle.to_le_bytes());
        things.extend_from_slice(&type_id.to_le_bytes());
        things.extend_from_slice(&flags.to_le_bytes());
    }
    let linedefs = [0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xFF, 0xFF];
    let sidedefs = [0; 30];
    let vertices = [0, 0, 0, 0, 64, 0, 0, 0];
    let segs = [0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    let subsectors = [1, 0, 0, 0];
    let mut sectors = [0; 26];
    sectors[2..4].copy_from_slice(&128_i16.to_le_bytes());
    sectors[20..22].copy_from_slice(&255_i16.to_le_bytes());
    let lumps: [(&str, &[u8]); 11] = [
        ("E1M1", b""),
        ("THINGS", &things),
        ("LINEDEFS", &linedefs),
        ("SIDEDEFS", &sidedefs),
        ("VERTEXES", &vertices),
        ("SEGS", &segs),
        ("SSECTORS", &subsectors),
        ("NODES", b""),
        ("SECTORS", &sectors),
        ("REJECT", b""),
        ("BLOCKMAP", b""),
    ];
    let mut bytes = b"PWAD".to_vec();
    bytes.extend_from_slice(&i32::try_from(lumps.len()).unwrap().to_le_bytes());
    let directory_offset =
        12 + lumps.iter().map(|(_, data)| data.len()).sum::<usize>();
    bytes.extend_from_slice(
        &i32::try_from(directory_offset).unwrap().to_le_bytes(),
    );
    let mut offset = 12_i32;
    for (_, data) in &lumps {
        bytes.extend_from_slice(data);
    }
    for (name, data) in lumps {
        bytes.extend_from_slice(&offset.to_le_bytes());
        bytes.extend_from_slice(
            &i32::try_from(data.len()).unwrap().to_le_bytes(),
        );
        let mut encoded_name = [0; 8];
        encoded_name[..name.len()].copy_from_slice(name.as_bytes());
        bytes.extend_from_slice(&encoded_name);
        offset += i32::try_from(data.len()).unwrap();
    }
    bytes
}

#[test]
fn runtime_things_keep_stable_decoded_order_identity() {
    let mut level = level();
    let first = RuntimeThing {
        id: RuntimeThingId(0),
        position: MapPoint { x: 8.0, y: 12.0 },
        height: 4.0,
        angle_degrees: 90,
        type_id: 3001,
        flags: 1,
        sector: RuntimeSectorId(0),
    };
    let second = RuntimeThing {
        id: RuntimeThingId(1),
        position: MapPoint { x: -8.0, y: 12.0 },
        height: 0.0,
        angle_degrees: 180,
        type_id: 3002,
        flags: 4,
        sector: RuntimeSectorId(1),
    };
    level.things.extend([first, second]);

    assert_eq!(level.things().copied().collect::<Vec<_>>(), [first, second]);
    assert_eq!(level.thing(RuntimeThingId(0)), Some(&first));
    assert_eq!(level.thing(RuntimeThingId(1)), Some(&second));
    assert_eq!(RuntimeThingId(1).index(), 1);
    assert_eq!(level.thing(RuntimeThingId(2)), None);
}

#[test]
fn runtime_retains_the_complete_decoded_map_snapshot() {
    let mut resources = ResourceStore::new();
    resources.mount_wad_bytes("runtime-map.wad", one_sector_map_wad()).unwrap();
    let marker = resources.find_map(LumpName::parse("E1M1").unwrap()).unwrap();
    let source_map = Arc::new(resources.decode_map(marker).unwrap());
    let textures = resources.decode_wall_textures().unwrap();
    let level = RuntimeLevel::from_decoded(
        Arc::clone(&source_map),
        CompatibilityProfile::DEFAULT,
        &textures,
    )
    .unwrap();

    let retained = level.source_map().unwrap();
    assert!(std::ptr::eq(retained, source_map.as_ref()));
    assert_eq!(retained.thing_count(), 2);
    assert_eq!(
        retained
            .things()
            .map(|thing| (thing.type_id, thing.flags))
            .collect::<Vec<_>>(),
        [(1, 7), (0xFEDC, 0xA55A)]
    );
    assert_eq!(level.things().count(), 2);
}

#[test]
fn player_spawns_select_the_requested_slot_and_last_duplicate() {
    let mut resources = ResourceStore::new();
    resources
        .mount_wad_bytes(
            "runtime-map.wad",
            one_sector_map_wad_with_things(&[
                (32, 16, 90, 2, 7),
                (48, 16, 180, 2, 7),
            ]),
        )
        .unwrap();
    let marker = resources.find_map(LumpName::parse("E1M1").unwrap()).unwrap();
    let source_map = Arc::new(resources.decode_map(marker).unwrap());
    let textures = resources.decode_wall_textures().unwrap();
    let level = RuntimeLevel::from_decoded(
        source_map,
        CompatibilityProfile::DEFAULT,
        &textures,
    )
    .unwrap();

    assert_eq!(level.player_start(DoomPlayerNumber::One), None);
    assert_eq!(
        level.player_start(DoomPlayerNumber::Two).unwrap().position,
        MapPoint { x: 48.0, y: 16.0 }
    );
    assert_eq!(
        crate::PlayerBody::spawn_for_player(&level, DoomPlayerNumber::One),
        Err(crate::PlayerSpawnError::MissingStart)
    );
    let player =
        crate::PlayerBody::spawn_for_player(&level, DoomPlayerNumber::Two)
            .unwrap();
    assert_eq!(player.position(), MapPoint { x: 48.0, y: 16.0 });
    assert_eq!(player.yaw_radians(), std::f64::consts::PI);
    assert_eq!(player.player_number(), DoomPlayerNumber::Two);
}

#[test]
fn runtime_rejects_maps_without_action_game_parameters() {
    let mut resources = ResourceStore::new();
    resources.mount_wad_bytes("runtime-map.wad", one_sector_map_wad()).unwrap();
    let marker = resources.find_map(LumpName::parse("E1M1").unwrap()).unwrap();
    let source_map = Arc::new(resources.decode_map(marker).unwrap());
    let textures = resources.decode_wall_textures().unwrap();
    let profile = CompatibilityProfile::new(
        crate::compat::GameFamily::Hexen,
        crate::compat::CompatLevel::Doom19,
    );

    assert_eq!(
        RuntimeLevel::from_decoded(source_map, profile, &textures).unwrap_err(),
        RuntimeMapError::UnsupportedActionGame {
            map: "E1M1".to_owned(),
            game: crate::compat::GameFamily::Hexen,
        }
    );
}

#[test]
fn runtime_rejects_unconfigured_compatibility_standards() {
    let mut resources = ResourceStore::new();
    resources.mount_wad_bytes("runtime-map.wad", one_sector_map_wad()).unwrap();
    let marker = resources.find_map(LumpName::parse("E1M1").unwrap()).unwrap();
    let source_map = Arc::new(resources.decode_map(marker).unwrap());
    let textures = resources.decode_wall_textures().unwrap();
    for level in [
        crate::compat::CompatLevel::Mbf,
        crate::compat::CompatLevel::Mbf21,
        crate::compat::CompatLevel::Id24,
    ] {
        let profile =
            CompatibilityProfile::new(crate::compat::GameFamily::Doom, level);
        assert_eq!(
            RuntimeLevel::from_decoded(
                Arc::clone(&source_map),
                profile,
                &textures,
            )
            .unwrap_err(),
            RuntimeMapError::UnsupportedCompatibilityStandard {
                map: "E1M1".to_owned(),
                standard: level.standard(),
            }
        );
    }
}

#[test]
fn classic_skill_filters_map_things_and_new_game_restores_them() {
    let mut resources = ResourceStore::new();
    resources
        .mount_wad_bytes(
            "runtime-map.wad",
            one_sector_map_wad_with_things(&[
                (32, 16, 0, 1, 7),
                (48, 16, 180, 0xFEDC, 0x0002),
            ]),
        )
        .unwrap();
    let marker = resources.find_map(LumpName::parse("E1M1").unwrap()).unwrap();
    let source_map = Arc::new(resources.decode_map(marker).unwrap());
    let textures = resources.decode_wall_textures().unwrap();
    let mut level = RuntimeLevel::from_decoded(
        source_map,
        CompatibilityProfile::DEFAULT,
        &textures,
    )
    .unwrap();

    assert_eq!(level.skill(), SkillLevel::Medium);
    assert!(level.thing_spawned(RuntimeThingId(0)));
    assert!(level.thing_spawned(RuntimeThingId(1)));
    level.sectors[0].floor_height = 24.0;
    level.mark_thing_collected(RuntimeThingId(1));
    assert!(level.thing_collected(RuntimeThingId(1)));
    level.start_new_game(SkillLevel::Baby);
    assert_eq!(level.skill(), SkillLevel::Baby);
    assert_eq!(level.sectors[0].floor_height, 0.0);
    assert!(!level.thing_collected(RuntimeThingId(1)));
    assert!(level.thing_spawned(RuntimeThingId(0)));
    assert!(!level.thing_spawned(RuntimeThingId(1)));
    level.start_new_game(SkillLevel::Hard);
    assert!(!level.thing_spawned(RuntimeThingId(1)));
}

#[test]
fn multiplayer_only_things_are_not_spawned_in_single_player() {
    let mut resources = ResourceStore::new();
    resources
        .mount_wad_bytes(
            "runtime-map.wad",
            one_sector_map_wad_with_things(&[
                (32, 16, 0, 1, 0x0017),
                (40, 16, 0, 2001, 0x0017),
                (48, 16, 0, 2001, 0x0007),
            ]),
        )
        .unwrap();
    let marker = resources.find_map(LumpName::parse("E1M1").unwrap()).unwrap();
    let source_map = Arc::new(resources.decode_map(marker).unwrap());
    let textures = resources.decode_wall_textures().unwrap();
    let level = RuntimeLevel::from_decoded(
        source_map,
        CompatibilityProfile::DEFAULT,
        &textures,
    )
    .unwrap();

    assert!(level.player_start(DoomPlayerNumber::One).is_some());
    assert!(!level.thing_spawned(RuntimeThingId(1)));
    assert!(level.thing_spawned(RuntimeThingId(2)));
}

#[test]
fn spawned_monsters_advance_their_states_on_the_world_tic() {
    let mut resources = ResourceStore::new();
    resources
        .mount_wad_bytes(
            "runtime-map.wad",
            one_sector_map_wad_with_things(&[
                (32, 16, 0, 1, 7),
                (48, 16, 180, 3001, 7),
            ]),
        )
        .unwrap();
    let marker = resources.find_map(LumpName::parse("E1M1").unwrap()).unwrap();
    let source_map = Arc::new(resources.decode_map(marker).unwrap());
    let textures = resources.decode_wall_textures().unwrap();
    let mut level = RuntimeLevel::from_decoded(
        source_map,
        CompatibilityProfile::DEFAULT,
        &textures,
    )
    .unwrap();
    level.start_new_game(SkillLevel::Medium);
    let state =
        |level: &RuntimeLevel| *level.actors().next().unwrap().state().unwrap();
    let spawned = state(&level);
    assert_eq!(spawned.sprite_frame(), Some(("TROO", 'A')));
    assert!((1..=10).contains(&spawned.tics()));

    level.start_new_game(SkillLevel::Medium);
    assert_eq!(state(&level), spawned);

    let mut movers =
        crate::SectorMovers::new(&level, crate::SimulationRate::DEFAULT);
    movers.advance(&mut level, None, f64::from(spawned.tics()) / 35.0);
    assert_eq!(state(&level).sprite_frame(), Some(("TROO", 'B')));
    assert_eq!(state(&level).tics(), 10);
}

#[test]
fn monster_spawn_setting_survives_new_game_restarts() {
    let mut resources = ResourceStore::new();
    resources
        .mount_wad_bytes(
            "runtime-map.wad",
            one_sector_map_wad_with_things(&[
                (32, 16, 0, 1, 7),
                (48, 16, 180, 3001, 7),
                (16, 48, 0, 2035, 7),
            ]),
        )
        .unwrap();
    let marker = resources.find_map(LumpName::parse("E1M1").unwrap()).unwrap();
    let source_map = Arc::new(resources.decode_map(marker).unwrap());
    let textures = resources.decode_wall_textures().unwrap();
    let mut level = RuntimeLevel::from_decoded(
        source_map,
        CompatibilityProfile::DEFAULT,
        &textures,
    )
    .unwrap();

    level.start_new_game(SkillLevel::Medium);
    assert_eq!(level.actors().count(), 2);

    level.set_monsters_enabled(false);
    level.start_new_game(SkillLevel::Medium);
    assert_eq!(level.actors().count(), 1);
    assert!(!level.monsters_enabled());

    level.start_new_game(SkillLevel::Hard);
    assert_eq!(level.actors().count(), 1);
}

#[test]
fn teleport_destinations_follow_the_selected_skill() {
    let mut resources = ResourceStore::new();
    resources
        .mount_wad_bytes(
            "runtime-map.wad",
            one_sector_map_wad_with_things(&[
                (32, 16, 0, 1, 7),
                (16, 16, 90, 14, 0x0001),
                (48, 16, 180, 14, 0x0006),
            ]),
        )
        .unwrap();
    let marker = resources.find_map(LumpName::parse("E1M1").unwrap()).unwrap();
    let source_map = Arc::new(resources.decode_map(marker).unwrap());
    let textures = resources.decode_wall_textures().unwrap();
    let mut level = RuntimeLevel::from_decoded(
        source_map,
        CompatibilityProfile::DEFAULT,
        &textures,
    )
    .unwrap();
    level.sectors[0].tag = 5;

    let destination = level.teleport_destination(5).unwrap();
    assert_eq!(destination.position, MapPoint { x: 48.0, y: 16.0 });
    level.start_new_game(SkillLevel::Baby);
    level.sectors[0].tag = 5;
    let destination = level.teleport_destination(5).unwrap();
    assert_eq!(destination.position, MapPoint { x: 16.0, y: 16.0 });
    assert_eq!(destination.angle_degrees, 90);
}

#[test]
fn point_lookup_uses_classic_bsp_sides() {
    // The fixture partition points north, so east is its right side.
    let level = level();
    assert_eq!(
        level.point_sector(MapPoint { x: 1.0, y: 5.0 }),
        Ok(RuntimeSectorId(0))
    );
    assert_eq!(
        level.point_sector(MapPoint { x: -1.0, y: 5.0 }),
        Ok(RuntimeSectorId(1))
    );
    // A point on the partition itself resolves to the back child.
    assert_eq!(
        level.point_sector(MapPoint { x: 0.0, y: 5.0 }),
        Ok(RuntimeSectorId(1))
    );
}

#[test]
fn mutable_sector_state_is_independent_of_topology() {
    let mut level = level();
    let sector = level.point_sector(MapPoint { x: 1.0, y: 0.0 }).unwrap();
    level.sector_mut(sector).unwrap().floor_height = 48.0;
    assert_eq!(level.sector(sector).unwrap().floor_height, 48.0);
    assert_eq!(level.point_sector(MapPoint { x: 1.0, y: 0.0 }), Ok(sector));
}

#[test]
fn rejects_non_finite_points() {
    assert_eq!(
        level().point_sector(MapPoint { x: f64::NAN, y: 0.0 }),
        Err(RuntimeLookupError::NonFinitePoint)
    );
}

#[test]
fn detects_cycles_when_validating_bsp() {
    let nodes = [RuntimeNode {
        origin: MapPoint { x: 0.0, y: 0.0 },
        direction: MapPoint { x: 1.0, y: 0.0 },
        right: MapNodeChild::Node(0),
        left: MapNodeChild::Subsector(0),
    }];
    assert_eq!(
        validate_bsp(&nodes, 1),
        Err(RuntimeMapError::BspCycle { node: 0 })
    );
}

#[test]
fn grid_matches_all_linedef_collision_oracle_at_boundaries_and_fixtures() {
    let boundary_wall = (
        MapPoint { x: 128.0, y: -100.0 },
        MapPoint { x: 128.0, y: 100.0 },
        Some(0),
        None,
        0,
    );
    let portal = (
        MapPoint { x: -64.0, y: -100.0 },
        MapPoint { x: -64.0, y: 100.0 },
        Some(0),
        Some(1),
        0,
    );
    let level = RuntimeLevel::test_level(
        &[(0.0, 128.0), (24.0, 80.0)],
        &[boundary_wall, portal],
        MapPoint { x: 0.0, y: 0.0 },
    );
    for point in [
        MapPoint { x: 111.0, y: 0.0 },
        MapPoint { x: 112.0, y: 0.0 },
        MapPoint { x: 144.0, y: 0.0 },
        MapPoint { x: -64.0, y: 0.0 },
        MapPoint { x: 0.0, y: 500.0 },
    ] {
        assert_grid_matches_oracle(&level, point);
    }
}

#[test]
fn grid_overflow_lines_and_fallback_queries_remain_collision_candidates() {
    let extreme = (
        MapPoint { x: -1_000_000_000.0, y: 0.0 },
        MapPoint { x: 1_000_000_000.0, y: 0.0 },
        Some(0),
        None,
        0,
    );
    let nearby = (
        MapPoint { x: 256.0, y: -16.0 },
        MapPoint { x: 256.0, y: 16.0 },
        Some(0),
        None,
        0,
    );
    let level = RuntimeLevel::test_level(
        &[(0.0, 128.0)],
        &[extreme, nearby],
        MapPoint { x: 0.0, y: 0.0 },
    );
    assert_grid_matches_oracle(&level, MapPoint { x: 0.0, y: 0.0 });
    assert_eq!(
        level
            .line_candidates(
                MapPoint { x: -16.0, y: -16.0 },
                MapPoint { x: 16.0, y: 16.0 },
            )
            .len(),
        1
    );
    let oversized = level.line_candidates(
        MapPoint { x: -1_000_000.0, y: -1_000_000.0 },
        MapPoint { x: 1_000_000.0, y: 1_000_000.0 },
    );
    assert_eq!(oversized.len(), level.lines().len());
    let outside = level.line_candidates(
        MapPoint { x: f64::INFINITY, y: 0.0 },
        MapPoint { x: f64::INFINITY, y: 1.0 },
    );
    assert_eq!(outside.len(), level.lines().len());
}

#[test]
fn grid_prunes_unrelated_candidates_without_reordering() {
    let lines = [
        (
            MapPoint { x: 0.0, y: -64.0 },
            MapPoint { x: 0.0, y: 64.0 },
            Some(0),
            None,
            0,
        ),
        (
            MapPoint { x: 256.0, y: -64.0 },
            MapPoint { x: 256.0, y: 64.0 },
            Some(0),
            None,
            0,
        ),
        (
            MapPoint { x: 512.0, y: -64.0 },
            MapPoint { x: 512.0, y: 64.0 },
            Some(0),
            None,
            0,
        ),
        (
            MapPoint { x: 768.0, y: -64.0 },
            MapPoint { x: 768.0, y: 64.0 },
            Some(0),
            None,
            0,
        ),
    ];
    let level = RuntimeLevel::test_level(
        &[(0.0, 128.0)],
        &lines,
        MapPoint { x: 0.0, y: 0.0 },
    );
    let candidates = level.line_candidates(
        MapPoint { x: -16.0, y: -16.0 },
        MapPoint { x: 16.0, y: 16.0 },
    );
    assert_eq!(candidates, [0]);
    let far = level.line_candidates(
        MapPoint { x: 500.0, y: -16.0 },
        MapPoint { x: 780.0, y: 16.0 },
    );
    assert_eq!(far, [2, 3]);
}

#[test]
fn only_the_easiest_skill_halves_the_damage_the_player_takes() {
    let mut level = level();
    assert_eq!(level.player_damage(21), 21);
    level.start_new_game(SkillLevel::Baby);
    assert_eq!(level.player_damage(21), 10);
}

#[test]
fn line_candidates_sort_and_dedup_inline_and_past_the_inline_room() {
    use super::spatial::LineCandidates;
    for count in [10_usize, 200] {
        let mut candidates: LineCandidates =
            (0..count).rev().chain(0..count).collect();
        candidates.sort_and_dedup();
        let expected: Vec<usize> = (0..count).collect();
        assert_eq!(&candidates[..], &expected[..], "{count}");
        assert_eq!(candidates.into_iter().count(), count);
    }
}

fn playpal_wad() -> Vec<u8> {
    let palette = [9_u8; 768];
    let mut bytes = b"PWAD".to_vec();
    bytes.extend_from_slice(&1_i32.to_le_bytes());
    bytes.extend_from_slice(&(12 + 768_i32).to_le_bytes());
    bytes.extend_from_slice(&palette);
    bytes.extend_from_slice(&12_i32.to_le_bytes());
    bytes.extend_from_slice(&768_i32.to_le_bytes());
    bytes.extend_from_slice(b"PLAYPAL\0");
    bytes
}

#[test]
fn a_level_loads_from_mounted_resources_and_reports_its_stages() {
    let mut resources = ResourceStore::new();
    resources.mount_wad_bytes("runtime-map.wad", one_sector_map_wad()).unwrap();
    resources.mount_wad_bytes("palette.wad", playpal_wad()).unwrap();
    let (_, palette) = resources.decode_game_palettes().unwrap();
    let options = LevelOptions {
        skill: SkillLevel::Hard,
        no_monsters: true,
        fast: true,
        respawn: true,
    };
    let mut stages = Vec::new();

    let loaded = RuntimeLevel::load(
        &resources,
        LumpName::parse("E1M1").unwrap(),
        &palette,
        options,
        &mut |stage| stages.push(stage),
    )
    .unwrap();

    assert_eq!(
        stages,
        ["Parsing map", "Decoding map textures", "Building runtime level"]
    );
    assert_eq!(loaded.map.name(), "E1M1");
    let mut level = loaded.level;
    assert_eq!(level.options(), options);
    level.start_new_game(SkillLevel::Easy);
    assert_eq!(
        level.options(),
        LevelOptions { skill: SkillLevel::Easy, ..options }
    );
    assert!(std::ptr::eq(level.source_map().unwrap(), loaded.map.as_ref()));
    assert!(matches!(
        RuntimeLevel::load(
            &resources,
            LumpName::parse("MAP01").unwrap(),
            &palette,
            options,
            &mut |_| {},
        ),
        Err(LevelLoadError::MissingMap(_))
    ));
}

#[test]
fn a_scrolling_wall_reports_its_front_side_and_rate() {
    let mut resources = ResourceStore::new();
    resources.mount_wad_bytes("runtime-map.wad", one_sector_map_wad()).unwrap();
    let marker = resources.find_map(LumpName::parse("E1M1").unwrap()).unwrap();
    let source_map = Arc::new(resources.decode_map(marker).unwrap());
    let textures = resources.decode_wall_textures().unwrap();
    let mut level = RuntimeLevel::from_decoded(
        source_map,
        CompatibilityProfile::DEFAULT,
        &textures,
    )
    .unwrap();
    assert!(crate::scrolling_sides(&level).is_empty());

    level.set_test_line_special(0, 48);
    assert_eq!(crate::scrolling_sides(&level), [(0, 1)].into());
}

#[test]
fn trace_candidates_hold_every_crossed_line_and_skip_distant_cells() {
    use crate::level::line_trace::{point_on_front_side, trace_fraction};
    let mut lines = Vec::new();
    for x in -8..8 {
        for y in -8..8 {
            let start =
                MapPoint { x: f64::from(x) * 100.0, y: f64::from(y) * 100.0 };
            let end = MapPoint { x: start.x + 70.0, y: start.y + 40.0 };
            lines.push((start, end, Some(0), None, 0));
        }
    }
    let level = RuntimeLevel::test_level(
        &[(0.0, 128.0)],
        &lines,
        MapPoint { x: 0.0, y: 0.0 },
    );
    let segments = [
        ((-790.0, -790.0), (780.0, 760.0)),
        ((780.0, 760.0), (-790.0, -790.0)),
        ((-512.0, -512.0), (512.0, 512.0)),
        ((300.0, -800.0), (300.0, 800.0)),
        ((-800.0, 128.0), (800.0, 128.0)),
        ((-700.0, 650.0), (690.0, -610.0)),
        ((10.0, 10.0), (12.0, 11.0)),
    ];
    for ((fx, fy), (tx, ty)) in segments {
        let (from, to) = (MapPoint { x: fx, y: fy }, MapPoint { x: tx, y: ty });
        let candidates = level.trace_line_candidates(from, to);
        for (index, line) in level.lines().enumerate() {
            let crosses = point_on_front_side(from, line.start, line.end)
                != point_on_front_side(to, line.start, line.end)
                && trace_fraction(from, to, line.start, line.end).is_some();
            assert!(
                !crosses || candidates.contains(&index),
                "{from:?} -> {to:?} misses line {index}"
            );
        }
        assert!(
            candidates.len() < level.lines().len() / 2,
            "{from:?} -> {to:?}"
        );
    }
}

#[test]
fn blocklink_misses_skip_wide_actors_centered_beyond_the_classic_reach() {
    let at = |x| MapPoint { x, y: 64.0 };
    let mut level = RuntimeLevel::test_level(&[(0.0, 128.0)], &[], at(0.0));
    let wide = level
        .spawn_actor(RuntimeActorSpawn {
            position: at(1100.0),
            feet_z: 0.0,
            radius: 128.0,
            height: 64.0,
            health: 400,
            solid: true,
        })
        .unwrap();
    let near = |level: &RuntimeLevel| -> Vec<ActorId> {
        level.actors_near(at(960.0), 16.0).map(RuntimeActor::id).collect()
    };
    level.profile.flags.blocklink_misses = false;
    assert_eq!(near(&level), [wide]);
    level.profile.flags.blocklink_misses = true;
    assert!(near(&level).is_empty());
}

#[test]
fn actor_block_links_follow_spawns_moves_and_removals() {
    let at = |x| MapPoint { x, y: 0.0 };
    let mut level = RuntimeLevel::test_level(&[(0.0, 128.0)], &[], at(0.0));
    let mut spawn = |x, radius| {
        let solid = true;
        let body = RuntimeActorSpawn {
            position: at(x),
            feet_z: 0.0,
            radius,
            height: 56.0,
            health: 10,
            solid,
        };
        level.spawn_actor(body).unwrap()
    };
    let small = spawn(0.0, 20.0);
    let wide = spawn(1000.0, 128.0);
    let near = |level: &RuntimeLevel, x| -> Vec<ActorId> {
        level.actors_near(at(x), 16.0).map(RuntimeActor::id).collect()
    };
    assert_eq!(near(&level, 0.0), [small]);
    assert!(near(&level, 857.0).contains(&wide));
    let around_wide: Vec<_> =
        level.actors_near(at(1000.0), 300.0).map(RuntimeActor::id).collect();
    assert_eq!(around_wide, [wide], "linked to several blocks, found once");
    assert!(level.set_actor_pose(small, at(5000.0), 0.0));
    assert!(!near(&level, 0.0).contains(&small));
    assert_eq!(near(&level, 5000.0), [small]);
    level.set_test_blockmap_origin(MapPoint { x: -40.0, y: 16.0 });
    assert_eq!(near(&level, 5000.0), [small]);
    assert!(level.remove_actor(small).is_some());
    assert!(near(&level, 5000.0).is_empty());
}
