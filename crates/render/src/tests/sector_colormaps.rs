//! The colormap that walls and floors of a colored sector are drawn in.

use crate::mesh::TextureScroll;
use crate::{
    BlendOrder, HeightLimit, RendererSelection, SceneBatch, SceneColormap,
    SceneMaterial, SceneUpload, SceneVertex, SurfaceKind, SurfaceSize,
    TextureAnchor, ViewLight,
};

type Renderer = crate::Renderer<'static>;

/// Light rows of the game's colormap and of each other one.
const ROWS: u32 = 32;
/// Floor and ceiling, and a height below the floor.
const HEIGHTS: [f32; 4] = [0.0, 128.0, -64.0, -64.0];
/// Where the light table has the colormap of the sector.
const ENTRY: u32 = 1;

/// A wall to the north, a floor under the eye, and the same floor shown by a
/// surface below it. Each has its own place on the map.
fn surfaces(colormap: Option<u32>) -> Vec<SceneVertex> {
    let vertex = |position: [f32; 3], height_plane, surface| SceneVertex {
        position,
        uv: [0.0; 2],
        height_plane,
        height_limit: HeightLimit::None,
        texture_anchor: None,
        masked: None,
        light_sector: 0,
        colormap,
        surface,
        surface_id: None,
        scroll: TextureScroll { entry: None, texture_width: 1 },
    };
    let corners = [[-1.0, 0.0], [1.0, 0.0], [1.0, 1.0], [-1.0, 1.0]];
    let wall = corners.map(|[x, up]| {
        vertex([256.0 * x, 0.0, -64.0], up as u32, SurfaceKind::Wall)
    });
    let floor = |middle: f32, plane, texture_anchor| {
        corners.map(|[x, along]| SceneVertex {
            texture_anchor,
            ..vertex(
                [middle + 256.0 * x, 0.0, 512.0 * along - 256.0],
                plane,
                SurfaceKind::Plane,
            )
        })
    };
    let of_floor = TextureAnchor { plane: 0, offset: 0.0, texture_height: 1.0 };
    [wall, floor(1024.0, 0, None), floor(2048.0, 2, Some(of_floor))].concat()
}

/// The red of the three surfaces: 100 for the game's colormap and 200 for the
/// sector's, plus the light row.
fn seen(renderer: &mut Renderer) -> [u8; 3] {
    [
        ([0.0, 64.0, 0.0], [0.0, 0.0, -1.0]),
        ([1024.0, 64.0, 0.0], [0.001, -1.0, 0.0]),
        ([2048.0, 64.0, 0.0], [0.001, -1.0, 0.0]),
    ]
    .map(|(eye, forward)| {
        renderer.set_camera(eye, forward, 0).unwrap();
        let shot = renderer.screenshot().unwrap();
        let middle = (shot.height / 2 * shot.width + shot.width / 2) as usize;
        shot.rgba[4 * middle]
    })
}

fn upload(renderer: &mut Renderer, colormap: Option<u32>, lights: &[i32]) {
    let vertices = surfaces(colormap);
    let indices: Vec<_> = (0..3)
        .flat_map(|index| {
            [0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2]
                .map(|corner| 4 * index + corner)
        })
        .collect();
    let rows = |first: u8| (0..ROWS as u8).map(move |row| first + row);
    let pixels: Vec<_> = rows(100)
        .chain(rows(200))
        .flat_map(|red| [red, 0, 0, 255].repeat(256))
        .collect();
    renderer
        .set_scene(SceneUpload {
            vertices: &vertices,
            indices: &indices,
            materials: &[SceneMaterial {
                width: 1,
                height: 1,
                texels: &[7, 255],
                colors: None,
                drawn_size: None,
                sky_projection: Default::default(),
                cut_out: false,
                translucency: None,
            }],
            batches: &[SceneBatch {
                material: 0,
                first_index: 0,
                index_count: indices.len() as u32,
            }],
            clusters: &[],
            blend_order: &BlendOrder::default(),
            plane_heights: &HEIGHTS,
            sector_lights: lights,
            scroll_count: 0,
            colormap: SceneColormap { rows: 2 * ROWS, pixels: &pixels },
        })
        .unwrap();
}

#[test]
fn walls_and_floors_take_the_light_rows_of_their_sector_s_colormap() {
    let size = SurfaceSize::new(320, 180);
    let mut renderer =
        match Renderer::new_headless(size, RendererSelection::Auto) {
            Ok(renderer) => renderer,
            Err(error) => {
                eprintln!("SKIPPED: no headless renderer: {error}");
                return;
            }
        };
    renderer.set_screen_blocks(12);
    let sector_rows = ROWS as i32;

    upload(&mut renderer, None, &[96, sector_rows]);
    let plain = seen(&mut renderer);
    // Dark enough to tell the rows of the game's colormap apart.
    assert!(plain.iter().all(|red| (101..132).contains(red)), "{plain:?}");

    upload(&mut renderer, Some(ENTRY), &[96, 0]);
    assert_eq!(seen(&mut renderer), plain);
    renderer.set_sector_lights(&[96, sector_rows]).unwrap();
    assert_eq!(seen(&mut renderer), plain.map(|red| red + 100));

    // The colormap of a power replaces it.
    renderer.set_view_light(ViewLight {
        fixed_colormap: Some(1),
        ..ViewLight::default()
    });
    assert_eq!(seen(&mut renderer), [101; 3]);
}
