//! The texel each kind of surface shows after its texture has scrolled.

use std::f64::consts::FRAC_PI_2;

use crate::mesh::{TextureScroll, TextureShift};
use crate::{
    BlendOrder, HeightLimit, MaskedEdge, RendererSelection, SceneBatch,
    SceneColormap, SceneMaterial, SceneUpload, SceneVertex, SurfaceKind,
    SurfaceSize, TextureAnchor,
};

type Renderer = crate::Renderer<'static>;

/// Floor, ceiling and a height far below the floor.
const HEIGHTS: [f32; 4] = [0.0, 128.0, -64.0, -64.0];
const TEXTURE_SIZE: u16 = 64;
/// How many texels the texture takes to repeat its colours, each way.
const PATTERN: i32 = 16;
/// Distance between the surfaces, a whole number of textures.
const SPACING: f32 = 1024.0;

#[derive(Clone, Copy, Debug)]
enum Shape {
    Wall,
    /// A wall whose texture hangs once, from height 96 to 32.
    HungWall,
    Floor,
    /// The floor, shown by a surface far below it.
    ProjectedFloor,
}

/// Each surface with its entry in the table and the texel in the middle of
/// its view while nothing has scrolled.
const SURFACES: [(Shape, Option<u32>, [i32; 2]); 5] = [
    (Shape::Wall, Some(0), [0, 63]),
    (Shape::HungWall, Some(1), [0, 31]),
    (Shape::Floor, Some(2), [0, 0]),
    (Shape::ProjectedFloor, Some(3), [0, 0]),
    (Shape::Wall, None, [0, 63]),
];

fn quad(index: usize, shape: Shape, entry: Option<u32>) -> [SceneVertex; 4] {
    let middle = index as f32 * SPACING;
    let size = f32::from(TEXTURE_SIZE);
    [[-1.0, 0.0], [1.0, 0.0], [1.0, 1.0], [-1.0, 1.0]].map(|[x, along]| {
        let vertex = SceneVertex {
            position: [middle + 256.0 * x, 0.0, -size],
            uv: [256.0 * x / size, 0.0],
            height_plane: along as u32,
            height_limit: HeightLimit::None,
            texture_anchor: None,
            masked: None,
            light_sector: 0,
            colormap: None,
            surface: SurfaceKind::Wall,
            surface_id: None,
            scroll: TextureScroll { entry, texture_width: TEXTURE_SIZE },
        };
        let z = 256.0 * (2.0 * along - 1.0);
        let level = SceneVertex {
            position: [middle + 256.0 * x, 0.0, z],
            surface: SurfaceKind::Plane,
            ..vertex
        };
        match shape {
            Shape::Wall => SceneVertex {
                texture_anchor: Some(TextureAnchor {
                    plane: 1,
                    offset: 0.0,
                    texture_height: size,
                }),
                ..vertex
            },
            Shape::HungWall => SceneVertex {
                masked: Some(MaskedEdge {
                    floors: [0, 0],
                    on_floor: false,
                    top_offset: -32.0,
                    texture_height: size,
                    bottom: along == 0.0,
                    same_floor: true,
                    same_ceiling: true,
                    lower_texture: false,
                    upper_texture: false,
                    sky_ceiling: false,
                }),
                ..vertex
            },
            Shape::Floor => SceneVertex {
                height_plane: 0,
                uv: [256.0 * x / size, z / size],
                ..level
            },
            Shape::ProjectedFloor => SceneVertex {
                height_plane: 2,
                uv: [0.0; 2],
                texture_anchor: Some(TextureAnchor {
                    plane: 0,
                    offset: 0.0,
                    texture_height: size,
                }),
                ..level
            },
        }
    })
}

/// Uploads [`SURFACES`]. Palette index `i` shows as `[i, 255 - i, 128]`. The
/// texture has `detail` texels for each that it is drawn at, both ways.
fn upload(renderer: &mut Renderer, detail: i32) {
    let vertices: Vec<_> = (0..)
        .zip(SURFACES)
        .flat_map(|(index, (shape, entry, _))| quad(index, shape, entry))
        .collect();
    let indices: Vec<_> = (0..SURFACES.len() as u32)
        .flat_map(|index| {
            [0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2]
                .map(|corner| 4 * index + corner)
        })
        .collect();
    let size = i32::from(TEXTURE_SIZE) * detail;
    let texels: Vec<_> = (0..size * size)
        .map(|texel| [texel % size, texel / size].map(|it| it / detail))
        .flat_map(|texel| [color(texel), 255])
        .collect();
    let row = (0..=u8::MAX).flat_map(|index| [index, !index, 128, 255]);
    let colormap = row.collect::<Vec<_>>().repeat(32);
    renderer
        .set_scene(SceneUpload {
            vertices: &vertices,
            indices: &indices,
            materials: &[SceneMaterial {
                width: size as u32,
                height: size as u32,
                texels: &texels,
                colors: None,
                drawn_size: Some([TEXTURE_SIZE.into(); 2]),
                sky_projection: Default::default(),
                cut_out: true,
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
            sector_lights: &[255],
            scroll_count: 4,
            colormap: SceneColormap { rows: 32, pixels: &colormap },
        })
        .unwrap();
}

fn color([column, row]: [i32; 2]) -> u8 {
    let [column, row] = [column, row].map(|texel| texel.rem_euclid(PATTERN));
    (row * PATTERN + column) as u8
}

pub(super) fn shift(offset: [f64; 2]) -> TextureShift {
    TextureShift { offset, angle: 0.0 }
}

/// The palette index in the middle of the view of a surface.
fn seen(renderer: &mut Renderer, index: usize, shape: Shape) -> Option<u8> {
    let forward = match shape {
        Shape::Wall | Shape::HungWall => [0.0, 0.0, -1.0],
        Shape::Floor | Shape::ProjectedFloor => [0.001, -1.0, 0.0],
    };
    // Looks at the middle of a texel.
    seen_from(renderer, [index as f32 * SPACING + 0.5, 64.5, 0.5], forward)
}

/// The palette index in the middle of the view.
fn seen_from(
    renderer: &mut Renderer,
    eye: [f32; 3],
    forward: [f32; 3],
) -> Option<u8> {
    renderer.set_camera(eye, forward, 0).unwrap();
    let shot = renderer.screenshot().unwrap();
    let (pixels, _) = shot.rgba.as_chunks::<4>();
    let middle = (shot.height / 2 * shot.width + shot.width / 2) as usize;
    let [red, green, blue, _] = pixels[middle];
    (green == !red && blue == 128).then_some(red)
}

#[test]
fn textures_scroll_by_their_entry_of_the_table() {
    let size = SurfaceSize::new(320, 200);
    let mut renderer =
        match Renderer::new_headless(size, RendererSelection::Auto) {
            Ok(renderer) => renderer,
            Err(error) => {
                eprintln!("SKIPPED: no headless renderer: {error}");
                return;
            }
        };
    eprintln!("drawn by {}", renderer.adapter());
    renderer.set_screen_blocks(12);
    for detail in [1, 2] {
        upload(&mut renderer, detail);
        check_scrolls(&mut renderer);
    }
}

fn check_scrolls(renderer: &mut Renderer) {
    let far = 3_000_000.0;
    for scrolls in [
        [[0.0, 0.0]; 4],
        [[3.0, 5.0], [4.0, 6.0], [5.0, 7.0], [6.0, 8.0]],
        [[-3.0, -5.0], [-4.0, -6.0], [-5.0, -7.0], [-6.0, -8.0]],
        [[far + 1.0, -far], [-far, 9.0], [far, far + 2.0], [-far, far]],
    ] {
        renderer.set_texture_scrolls(&scrolls.map(shift)).unwrap();
        for (index, (shape, entry, [column, row])) in
            SURFACES.into_iter().enumerate()
        {
            let [across, up] =
                entry.map_or([0.0; 2], |entry| scrolls[entry as usize]);
            let expected = color([column + across as i32, row + up as i32]);
            assert_eq!(
                seen(renderer, index, shape),
                Some(expected),
                "{shape:?} scrolled by {:?}",
                [across, up]
            );
        }
    }

    // Hung only once, it leaves instead of coming round again.
    renderer.set_texture_scrolls(&[shift([0.0, 40.0]); 4]).unwrap();
    assert_eq!(seen(renderer, 1, Shape::HungWall), None);

    assert!(
        renderer.set_texture_scrolls(&[TextureShift::default(); 3]).is_err()
    );
}

#[test]
fn a_picture_of_any_size_covers_a_floor_texel_by_texel_shifted_and_turned() {
    let view = SurfaceSize::new(320, 200);
    let mut renderer =
        match Renderer::new_headless(view, RendererSelection::Auto) {
            Ok(renderer) => renderer,
            Err(error) => {
                eprintln!("SKIPPED: no headless renderer: {error}");
                return;
            }
        };
    renderer.set_screen_blocks(12);
    // Every column has a color of its own, and so has every row.
    let [width, height] = [12_i32, 20_i32];
    let index = |x: i32, y: i32| {
        (y.rem_euclid(height) * width + x.rem_euclid(width)) as u8
    };
    let texels: Vec<_> = (0..width * height)
        .flat_map(|texel| [index(texel % width, texel / width), 255])
        .collect();
    let row = (0..=u8::MAX).flat_map(|index| [index, !index, 128, 255]);
    let colormap = row.collect::<Vec<_>>().repeat(32);
    let vertices = [
        quad(0, Shape::Floor, Some(0)),
        quad(1, Shape::ProjectedFloor, Some(0)),
    ]
    .concat();
    let indices = [0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2];
    let indices = [indices, indices.map(|corner| 4 + corner)].concat();
    renderer
        .set_scene(SceneUpload {
            vertices: &vertices,
            indices: &indices,
            materials: &[SceneMaterial {
                width: width as u32,
                height: height as u32,
                texels: &texels,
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
            sector_lights: &[255],
            scroll_count: 1,
            colormap: SceneColormap { rows: 32, pixels: &colormap },
        })
        .unwrap();
    for [across, up] in [[0, 0], [5, -7], [3_000_001, -3_000_002]] {
        let scroll = shift([f64::from(across), f64::from(up)]);
        for quarters in 0..4 {
            let angle = f64::from(quarters) * FRAC_PI_2;
            renderer
                .set_texture_scrolls(&[TextureShift { angle, ..scroll }])
                .unwrap();
            for surface in [0, 1] {
                let middle = surface * SPACING as i32;
                for [x, z] in [[0, 0], [41, 77], [-100, 13]] {
                    let eye = [(middle + x) as f32 + 0.5, 64.5, z as f32 + 0.5];
                    // A quarter turn puts what lies to the east to the north.
                    let mut texel = [middle + x + across, z + up];
                    for _ in 0..quarters {
                        texel = [-1 - texel[1], texel[0]];
                    }
                    assert_eq!(
                        seen_from(&mut renderer, eye, [0.001, -1.0, 0.0]),
                        Some(index(texel[0], texel[1])),
                        "at {x}, {z} of surface {surface}, shifted by \
                         {across}, {up} and turned {quarters} quarters"
                    );
                }
            }
        }
    }
}

#[test]
fn the_flat_at_the_far_edge_shows_below_an_open_step() {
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
    let floor = quad(0, Shape::Floor, None).map(|vertex| SceneVertex {
        height_limit: HeightLimit::Past(2),
        ..vertex
    });
    let vertices = [floor, floor].concat();
    let edges: Vec<_> = (0..8)
        .map(|index| {
            let x = if index < 4 { 256.0 } else { -256.0 };
            (index, [x, -x, x, x])
        })
        .collect();
    let texels = [[0, 255], [1, 255]];
    let materials = texels.each_ref().map(|texels| SceneMaterial {
        width: 1,
        height: 1,
        texels,
        colors: None,
        drawn_size: None,
        sky_projection: Default::default(),
        cut_out: false,
        translucency: None,
    });
    let colormap = [255, 0, 0, 255, 0, 255, 0, 255].repeat(128 * 32);
    renderer
        .set_scene_with_steps(
            SceneUpload {
                vertices: &vertices,
                indices: &[0, 2, 1, 0, 3, 2, 4, 6, 5, 4, 7, 6],
                materials: &materials,
                batches: &[0, 1].map(|material| SceneBatch {
                    material,
                    first_index: material as u32 * 6,
                    index_count: 6,
                }),
                clusters: &[],
                blend_order: &BlendOrder::default(),
                plane_heights: &[0.0, 192.0, 128.0, 192.0],
                sector_lights: &[255, 255],
                scroll_count: 0,
                colormap: SceneColormap { rows: 32, pixels: &colormap },
            },
            &edges,
        )
        .unwrap();
    for (x, expected) in [(-320.0, [255, 0, 0, 255]), (320.0, [0, 255, 0, 255])]
    {
        renderer.set_camera([x, 41.0, 0.0], [-x, -41.0, 0.0], 0).unwrap();
        let image = renderer.screenshot().unwrap();
        let (pixels, _) = image.rgba.as_chunks::<4>();
        assert_eq!(
            pixels[(image.height / 2 * image.width + image.width / 2) as usize],
            expected
        );
    }
}
