// The small map of the documentation examples. They include this file as
// the module `room`, since it is no part of the library.

use redlink_definitions::{
    CompatLevel, GameDefinitions, MapData, MapFormat, MapLinedef, MapNode,
    MapNodeChild, MapSector, MapSeg, MapSidedef, MapSubsector, MapThing,
    MapVertex,
};
use redlink_engine::{PlayerBody, RuntimeLevel, RuntimeMapError, World};

/// A square room, sector 0, from -128 to 128. A door, sector 1, fills its
/// east side behind line 2. The player starts at the center facing the door,
/// with an imp to the west and a stimpack to the south.
pub fn map() -> MapData {
    let corners = [
        (-128, -128),
        (-128, 128),
        (128, 128),
        (128, -128),
        (192, 128),
        (192, -128),
    ];
    // Start, end, and the sectors in front and behind.
    let lines = [
        (0, 1, 0, None),
        (1, 2, 0, None),
        (2, 3, 0, Some(1)),
        (3, 0, 0, None),
        (2, 4, 1, None),
        (4, 5, 1, None),
        (5, 3, 1, None),
    ];
    let mut sidedefs = Vec::new();
    let mut side = |sector| {
        sidedefs.push(MapSidedef {
            sector,
            x_offset: 0,
            y_offset: 0,
            upper: None,
            lower: None,
            middle: None,
        });
        sidedefs.len() - 1
    };
    let linedefs: Vec<_> = lines
        .iter()
        .map(|&(start, end, front, back)| MapLinedef {
            start,
            end,
            front: Some(side(front)),
            back: back.map(&mut side),
            // Two-sided, and a door that opens and closes when used.
            flags: if back.is_some() { 4 } else { 0 },
            special: i32::from(back.is_some()),
            tag: 0,
        })
        .collect();
    let seg = |line: usize, direction| {
        let (start, end, ..) = lines[line];
        let (start, end) =
            if direction == 0 { (start, end) } else { (end, start) };
        MapSeg { start, end, linedef: Some(line), direction }
    };
    let sector = |ceiling_height, special, tag| MapSector {
        floor_height: 0,
        ceiling_height,
        floor_flat: None,
        ceiling_flat: None,
        light_level: 160,
        special,
        tag,
    };
    let thing = |type_id, x, y| MapThing {
        x,
        y,
        height: 0.0,
        angle: 0,
        type_id,
        // On every skill.
        flags: 7,
    };
    MapData {
        name: "MAP01".to_owned(),
        format: MapFormat::Doom,
        strife: false,
        vertices: corners
            .iter()
            .map(|&(x, y)| MapVertex { x: f64::from(x), y: f64::from(y) })
            .collect(),
        linedefs,
        sidedefs,
        // The door is a secret, special 9, with tag 7.
        sectors: vec![sector(128, 0, 0), sector(0, 9, 7)],
        segs: vec![
            seg(0, 0),
            seg(1, 0),
            seg(2, 0),
            seg(3, 0),
            seg(2, 1),
            seg(4, 0),
            seg(5, 0),
            seg(6, 0),
        ],
        subsectors: vec![
            MapSubsector { first_seg: 0, seg_count: 4 },
            MapSubsector { first_seg: 4, seg_count: 4 },
        ],
        nodes: vec![MapNode {
            x: 128,
            y: 0,
            dx: 0,
            dy: 1,
            right: MapNodeChild::Subsector(1),
            left: MapNodeChild::Subsector(0),
        }],
        things: vec![
            thing(1, 0.0, 0.0),
            thing(3001, -96.0, 0.0),
            thing(2011, 0.0, -64.0),
        ],
        reject: Vec::new(),
        blockmap_origin: Some((-136, -136)),
    }
}

/// The level of [`map`] under the rules of Doom 1.9.
pub fn level() -> Result<RuntimeLevel, RuntimeMapError> {
    let map = map();
    let profile = RuntimeLevel::start_profile(&map, CompatLevel::Doom19);
    RuntimeLevel::start(
        &map,
        profile,
        GameDefinitions::builtin(),
        &|_| None,
        &[],
        Default::default(),
        None,
    )
}

/// The same level with its player.
pub fn world() -> Result<World, Box<dyn std::error::Error>> {
    let level = level()?;
    let player = PlayerBody::spawn(&level)?;
    Ok(World::new(level, player))
}
