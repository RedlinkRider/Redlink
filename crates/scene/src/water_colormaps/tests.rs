use redlink_definitions::{
    CompatLevel, CompatibilityProfile, GameDefinitions, GameFamily,
};
use redlink_engine::LevelOptions;

use super::*;

pub(crate) fn shorts(values: &[i16]) -> Vec<u8> {
    values.iter().flat_map(|value| value.to_le_bytes()).collect()
}

pub(crate) fn wad(lumps: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let (mut data, mut directory) = (Vec::new(), Vec::new());
    for (name, bytes) in lumps {
        directory.extend((12 + data.len() as u32).to_le_bytes());
        directory.extend((bytes.len() as u32).to_le_bytes());
        let mut padded = [0; 8];
        padded[..name.len()].copy_from_slice(name.as_bytes());
        directory.extend(padded);
        data.extend(bytes);
    }
    let count = lumps.len() as u32;
    let start = 12 + data.len() as u32;
    [b"PWAD", &count.to_le_bytes(), &start.to_le_bytes(), &*data, &*directory]
        .concat()
}

/// A square room that is its own control sector. The line that makes it so
/// names REDMAP and WATERMAP for a view from above and inside, and no
/// colormap for one from below.
fn room() -> Vec<u8> {
    let mut linedefs = shorts(&[0, 1, 1, 242, 0, 0, -1]);
    for line in 1..4 {
        linedefs.extend(shorts(&[line, (line + 1) % 4, 1, 0, 0, 1, -1]));
    }
    let side = |[upper, lower, middle]: [&[u8; 8]; 3]| {
        [&[0; 4][..], upper, lower, middle, &[0; 2]].concat()
    };
    let none = b"-\0\0\0\0\0\0\0";
    let mut sidedefs = side([b"REDMAP\0\0", none, b"WATERMAP"]);
    sidedefs.extend(side([none; 3]));
    let segs = (0..4).flat_map(|line| [line, (line + 1) % 4, 0, line, 0, 0]);
    let mut colors = vec![0; 768];
    colors[3..9].copy_from_slice(&[200, 0, 0, 100, 30, 20]);
    let game = (0..34).flat_map(|_| 0..=u8::MAX).collect();
    wad(&[
        ("PLAYPAL", colors),
        ("COLORMAP", game),
        ("C_START", vec![]),
        ("REDMAP", vec![1; 34 * 256]),
        ("C_END", vec![]),
        ("MAP01", vec![]),
        ("THINGS", vec![]),
        ("LINEDEFS", linedefs),
        ("SIDEDEFS", sidedefs),
        ("VERTEXES", shorts(&[0, 0, 0, 64, 64, 64, 64, 0])),
        ("SEGS", shorts(&segs.collect::<Vec<_>>())),
        ("SSECTORS", shorts(&[4, 0])),
        ("NODES", vec![]),
        ("SECTORS", vec![0; 26]),
        ("REJECT", vec![0]),
    ])
}

#[test]
fn the_view_takes_the_colormap_that_the_control_line_names_for_it() {
    let mut resources = ResourceStore::new();
    resources.mount_wad_bytes("room.wad", room()).unwrap();
    let (palettes, palette) = resources.decode_game_palettes().unwrap();
    let name = LumpName::parse("MAP01").unwrap();
    let loaded = resources.load_map(name, &palette).unwrap();
    // The red and green that palette index 1 has from each view.
    let colors = |compat| {
        let level = RuntimeLevel::start(
            &loaded.data,
            CompatibilityProfile::new(GameFamily::Doom, compat),
            GameDefinitions::builtin(),
            &|_| None,
            &[],
            LevelOptions::default(),
            None,
        )
        .unwrap();
        let colormaps = WaterColormaps::decode(
            &resources,
            &loaded.map,
            &level,
            &palette,
            &palettes,
        )
        .unwrap();
        let camera = CameraPose::from_map(32., 32., 41., 0., 0.).unwrap();
        [WaterView::Above, WaterView::Between, WaterView::Below].map(|view| {
            let colormap = colormaps.at(&level, &camera, view)?;
            let lit = &colormaps.palettes(colormap)?.first()?.lit;
            // In light row 5.
            Some([lit[(5 * 256 + 1) * 4], lit[(5 * 256 + 1) * 4 + 1]])
        })
    };
    assert_eq!(
        colors(CompatLevel::Boom),
        [Some([200, 0]), Some([100, 30]), None]
    );
    assert_eq!(colors(CompatLevel::Doom19), [None; 3]);
}
