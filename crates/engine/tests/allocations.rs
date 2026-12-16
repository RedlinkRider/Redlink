//! Checks that a warmed-up world tic allocates no more than it did when
//! the check was added. It runs in its own test binary, since it replaces
//! the global allocator.

use std::alloc::System;

use redlink_engine::{
    CompatibilityProfile, PlayerBody, PlayerCommand, RuntimeLevel,
    SectorMovers, SimulationRate, SkillLevel, step_player,
};
use redlink_resources::{LumpName, ResourceStore};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

#[global_allocator]
static ALLOCATOR: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

/// The most allocations one warmed-up tic made when this check was added.
/// Lower it as the tic stops allocating, until it reaches zero.
const MAX_TIC_ALLOCATIONS: usize = 4;
const WARM_UP_TICS: u32 = 350;
const MEASURED_TICS: u32 = 70;

/// Allocations and reallocations `run` makes.
fn allocations_in(run: impl FnOnce()) -> usize {
    let region = Region::new(ALLOCATOR);
    run();
    let stats = region.change();
    stats.allocations + stats.reallocations
}

const PLAYER_START: u16 = 1;
const IMP: u16 = 3001;
const ZOMBIEMAN: u16 = 3004;
const ALL_SKILLS: u16 = 7;

/// A WAD holding E1M1, a square room 1024 units across with the player
/// and a few monsters.
fn room_wad() -> Vec<u8> {
    let le = |values: &[i16]| -> Vec<u8> {
        values.iter().flat_map(|value| value.to_le_bytes()).collect()
    };
    let things: Vec<u8> = [
        (-300, 0, PLAYER_START),
        (200, 150, IMP),
        (200, -150, IMP),
        (300, 0, ZOMBIEMAN),
    ]
    .iter()
    .flat_map(|&(x, y, kind)| le(&[x, y, 0, kind as i16, ALL_SKILLS as i16]))
    .collect();
    // Clockwise, so each line's front faces into the room.
    let vertices = le(&[-512, -512, -512, 512, 512, 512, 512, -512]);
    let mut linedefs = Vec::new();
    let mut sidedefs = Vec::new();
    let mut segs = Vec::new();
    for (line, angle) in [0x4000_u16, 0, 0xC000, 0x8000].into_iter().enumerate()
    {
        let (start, end) = (line as i16, ((line + 1) % 4) as i16);
        linedefs.extend(le(&[start, end, 1, 0, 0, line as i16, -1]));
        sidedefs.extend([0; 28]);
        sidedefs.extend(le(&[0]));
        segs.extend(le(&[start, end, angle as i16, line as i16, 0, 0]));
    }
    let subsectors = le(&[4, 0]);
    let mut sectors = le(&[0, 128]);
    sectors.extend([0; 16]);
    sectors.extend(le(&[160, 0, 0]));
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
    let data_size: usize = lumps.iter().map(|(_, data)| data.len()).sum();
    let mut bytes = b"PWAD".to_vec();
    bytes.extend((lumps.len() as i32).to_le_bytes());
    bytes.extend(((12 + data_size) as i32).to_le_bytes());
    for (_, data) in &lumps {
        bytes.extend_from_slice(data);
    }
    let mut offset = 12_i32;
    for (name, data) in lumps {
        bytes.extend(offset.to_le_bytes());
        bytes.extend((data.len() as i32).to_le_bytes());
        let mut encoded = [0; 8];
        for (byte, letter) in encoded.iter_mut().zip(name.bytes()) {
            *byte = letter;
        }
        bytes.extend(encoded);
        offset += data.len() as i32;
    }
    bytes
}

type World = (RuntimeLevel, SectorMovers, PlayerBody);

fn world() -> Result<World, Box<dyn std::error::Error>> {
    let mut resources = ResourceStore::new();
    resources.mount_wad_bytes("room.wad", room_wad())?;
    let marker = resources
        .find_map(LumpName::parse("E1M1")?)
        .ok_or("the room WAD has no E1M1")?;
    let map = resources.decode_map(marker)?.map_data();
    let textures = resources.decode_wall_textures()?;
    let mut level = RuntimeLevel::from_map_data(
        &map,
        CompatibilityProfile::DEFAULT,
        &|name| textures.side_height(name),
    )?;
    level.start_new_game(SkillLevel::from_number(3));
    let movers = SectorMovers::new(&mut level, SimulationRate::DEFAULT);
    let body = PlayerBody::spawn(&level)
        .map_err(|error| format!("no player start: {error:?}"))?;
    Ok((level, movers, body))
}

#[test]
fn a_warmed_up_world_tic_allocates_no_more_than_before() {
    let (mut level, mut movers, mut body) = world().unwrap();
    let step = SimulationRate::DEFAULT.step_seconds();
    let tic = |level: &mut RuntimeLevel,
               movers: &mut SectorMovers,
               body: &mut PlayerBody| {
        body.hold_attack(true);
        step_player(level, movers, body, PlayerCommand::default(), false, step);
    };
    for _ in 0..WARM_UP_TICS {
        tic(&mut level, &mut movers, &mut body);
    }
    let per_tic: Vec<usize> = (0..MEASURED_TICS)
        .map(|_| allocations_in(|| tic(&mut level, &mut movers, &mut body)))
        .collect();
    let most = per_tic.iter().copied().max().unwrap_or_default();
    assert!(most <= MAX_TIC_ALLOCATIONS, "allocations per tic: {per_tic:?}");
    assert!(level.kill_totals().0 > 0, "the run should see some combat");
}
