//! The texel a transferred sky shows ahead, against its CPU reference.

use super::texture_scroll::shift;
use crate::mesh::TextureScroll;
use crate::{
    BlendOrder, HeightLimit, RendererSelection, SceneBatch, SceneColormap,
    SceneMaterial, SceneUpload, SceneVertex, SkyProjection, SurfaceKind,
    SurfaceSize, transferred_sky_texel,
};

type Renderer = crate::Renderer<'static>;

/// How many texels the texture takes to repeat its colours, each way.
const PATTERN: i32 = 16;
const WIDTH: i32 = 64;
/// Taller than a classic sky, so that its placement shows.
const HEIGHT: i32 = 208;

fn color([column, row]: [i32; 2]) -> u8 {
    let column = column.rem_euclid(PATTERN);
    (row.rem_euclid(HEIGHT) % PATTERN * PATTERN + column) as u8
}

/// Uploads a wall of sky with `offsets` before an eye that looks north.
/// Palette index `i` shows as `[i, 255 - i, 128]`.
fn upload(renderer: &mut Renderer, mirrored: bool, offsets: [f32; 2]) {
    let vertices =
        [(-1.0, 0), (1.0, 0), (1.0, 1), (-1.0, 1)].map(|(x, plane)| {
            SceneVertex {
                position: [256.0 * x, 0.0, -64.0],
                uv: offsets,
                height_plane: plane,
                height_limit: HeightLimit::None,
                texture_anchor: None,
                masked: None,
                light_sector: 0,
                colormap: None,
                surface: SurfaceKind::Sky,
                surface_id: None,
                scroll: TextureScroll { entry: Some(0), texture_width: 64 },
            }
        });
    let texels: Vec<_> = (0..WIDTH * HEIGHT)
        .flat_map(|texel| [color([texel % WIDTH, texel / WIDTH]), 255])
        .collect();
    let row = (0..=u8::MAX).flat_map(|index| [index, !index, 128, 255]);
    let colormap = row.collect::<Vec<_>>().repeat(32);
    renderer
        .set_scene(SceneUpload {
            vertices: &vertices,
            indices: &[0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2],
            materials: &[SceneMaterial {
                width: WIDTH as u32,
                height: HEIGHT as u32,
                texels: &texels,
                sky_projection: SkyProjection::Transferred { mirrored },
                cut_out: false,
                translucency: None,
            }],
            batches: &[SceneBatch {
                material: 0,
                first_index: 0,
                index_count: 12,
            }],
            clusters: &[],
            blend_order: &BlendOrder::default(),
            plane_heights: &[0.0, 1024.0],
            sector_lights: &[255],
            scroll_count: 1,
            colormap: SceneColormap { rows: 32, pixels: &colormap },
        })
        .unwrap();
}

/// The palette index just off the middle of the view along `forward`.
fn seen(renderer: &mut Renderer, forward: [f32; 3]) -> Option<u8> {
    renderer.set_camera([0.0, 512.0, 0.0], forward, 0).unwrap();
    let shot = renderer.screenshot().unwrap();
    let (pixels, _) = shot.rgba.as_chunks::<4>();
    let middle = (shot.height / 2 * shot.width + shot.width / 2) as usize;
    let [red, green, blue, _] = pixels[middle];
    (green == !red && blue == 128).then_some(red)
}

#[test]
fn a_transferred_sky_is_placed_turned_and_scrolled_as_its_reference() {
    // Fine enough that the pixel beside the middle is in the same column.
    let size = SurfaceSize::new(1280, 800);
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

    // Looks up at the middle of a column and a row.
    let angle = (256.5 / 1024.0) * std::f32::consts::TAU;
    let forward = [angle.cos(), 0.353, -angle.sin()];
    let ahead = [forward[0], forward[2]];
    for (mirrored, offsets) in [
        (true, [0.0, 0.0]),
        (false, [0.0, 0.0]),
        (true, [192.0, 8.0]),
        (false, [192.0, -24.0]),
    ] {
        upload(&mut renderer, mirrored, offsets);
        for scrolled in [[0.0, 0.0], [320.0, 5.0], [-320.0, -400.0]] {
            renderer.set_texture_scrolls(&[shift(scrolled)]).unwrap();
            let moved = [0, 1].map(|at| offsets[at] + scrolled[at] as f32);
            let texel = transferred_sky_texel(
                forward,
                ahead,
                HEIGHT as u32,
                moved,
                mirrored,
            );
            // The other sky modes place it alike.
            for dynamic in [false, true] {
                renderer.set_dynamic_sky(dynamic);
                assert_eq!(
                    seen(&mut renderer, forward),
                    Some(color(texel.map(|at| at.floor() as i32))),
                    "mirrored: {mirrored}, moved by {moved:?}"
                );
            }
        }
    }
}
