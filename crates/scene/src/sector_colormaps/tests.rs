use redlink_definitions::{
    CompatLevel, CompatibilityProfile, GameDefinitions, GameFamily,
};
use redlink_engine::LevelOptions;

use super::*;
use crate::water_colormaps::tests::{shorts, wad};

/// Light rows of the game's colormap in this test, and of each other one.
const GAME_ROWS: u32 = 34;
const ROWS: u32 = 32;

/// A square room with four lines 2075, which name colormaps for the front and
/// the back in place of their upper and lower textures.
fn room(names: [[&[u8; 8]; 2]; 4]) -> Vec<u8> {
    let lines = (0..4)
        .flat_map(|line| shorts(&[line, (line + 1) % 4, 1, 2075, 5, line, -1]));
    let none = b"-\0\0\0\0\0\0\0";
    let sides = names.into_iter().flat_map(|[upper, lower]| {
        [&[0; 4][..], upper, lower, none, &[0; 2]].concat()
    });
    let segs = (0..4).flat_map(|line| [line, (line + 1) % 4, 0, line, 0, 0]);
    let mut colors = vec![0; 768];
    colors[3..9].copy_from_slice(&[200, 0, 0, 100, 30, 20]);
    wad(&[
        ("PLAYPAL", colors),
        ("COLORMAP", (0..34).flat_map(|_| 0..=u8::MAX).collect()),
        ("CC_START", vec![]),
        ("REDMAP", vec![1; 34 * 256]),
        ("DIMMAP", vec![2; 34 * 256]),
        ("CC_END", vec![]),
        ("MAP01", vec![]),
        ("THINGS", vec![]),
        ("LINEDEFS", lines.collect()),
        ("SIDEDEFS", sides.collect()),
        ("VERTEXES", shorts(&[0, 0, 0, 64, 64, 64, 64, 0])),
        ("SEGS", shorts(&segs.collect::<Vec<_>>())),
        ("SSECTORS", shorts(&[4, 0])),
        ("NODES", vec![]),
        ("SECTORS", [vec![0; 24], shorts(&[5])].concat()),
        ("REJECT", vec![0]),
    ])
}

#[test]
fn each_name_adds_its_colormap_once_after_that_of_the_game() {
    let (red, dim, none) = (b"REDMAP\0\0", b"DIMMAP\0\0", b"NOMAP\0\0\0");
    let mut resources = ResourceStore::new();
    let wad = room([[red, dim], [none, red], [none, none], [dim, none]]);
    resources.mount_wad_bytes("room.wad", wad).unwrap();
    let (palettes, palette) = resources.decode_game_palettes().unwrap();
    let name = LumpName::parse("MAP01").unwrap();
    let loaded = resources.load_map(name, &palette).unwrap();
    let decode = |compat| {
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
        let view = redlink_render::ViewPalette::all(
            &palettes,
            &resources.decode_game_colormaps().unwrap(),
        );
        let mut assets = SceneAssets {
            materials: Vec::new(),
            high_resolution: Vec::new(),
            translucency: Vec::new(),
            skies: Vec::new(),
            colormap: view[0].lit.clone(),
            colormap_rows: GAME_ROWS,
            view_palettes: view,
        };
        let colormaps = SectorColormaps::decode(
            &resources,
            &loaded.map,
            &level,
            &palette,
            &palettes,
            &mut assets,
        )
        .unwrap();
        (level, colormaps, assets)
    };

    let (level, colormaps, assets) = decode(CompatLevel::Mbf21);
    let (reds, dims) = (GAME_ROWS, GAME_ROWS + ROWS);
    assert_eq!(assets.colormap_rows, dims + ROWS);
    let color = |row: u32| assets.colormap[row as usize * 1024];
    assert_eq!([0, reds, dims - 1, dims].map(color), [0, 200, 200, 100]);
    assert_eq!(assets.view_palettes[0].lit, assets.colormap);

    // The last line with the sector's tag names it at the start.
    assert_eq!(colormaps.first_rows(&level).collect::<Vec<_>>(), [dims]);
    let mut sector = level.sectors().next().unwrap().clone();
    let rows = [0, 1, 2, 3].map(|line| {
        [true, false].map(|from_front| {
            sector.colormap = Some(LineCrossing { line, from_front });
            colormaps.first_row(&sector)
        })
    });
    assert_eq!(rows, [[reds, dims], [0, reds], [0, 0], [dims, 0]]);

    // Under rules without these lines nothing changes.
    let (level, colormaps, assets) = decode(CompatLevel::Boom);
    assert_eq!(colormaps.first_rows(&level).collect::<Vec<_>>(), [0]);
    assert_eq!(assets.colormap_rows, GAME_ROWS);
}
