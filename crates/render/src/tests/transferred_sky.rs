//! The texel that transferred skies and those a WAD defines show ahead,
//! against their CPU references.

use super::texture_scroll::shift;
use crate::mesh::TextureScroll;
use crate::{
    BlendOrder, HeightLimit, MaterialLayer, RendererSelection, SceneBatch,
    SceneColormap, SceneMaterial, SceneUpload, SceneVertex, SkyFront,
    SkyProjection, SkySource, SurfaceKind, SurfaceSize, classic_sky_texel,
    defined_sky_texel, transferred_sky_texel,
};

use redlink_resources::SkyLayer;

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

/// Uploads a wall of sky with `offsets` before an eye that looks north. The
/// texture has `detail` texels for each that it is drawn at, both ways.
/// Palette index `i` shows as `[i, 255 - i, 128]`.
fn upload(
    renderer: &mut Renderer,
    detail: i32,
    sky_projection: SkyProjection<'_>,
    offsets: [f32; 2],
) {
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
    let [width, height] = [WIDTH * detail, HEIGHT * detail];
    let texels: Vec<_> = (0..width * height)
        .map(|texel| [texel % width, texel / width].map(|it| it / detail))
        .flat_map(|texel| [color(texel), 255])
        .collect();
    let row = (0..=u8::MAX).flat_map(|index| [index, !index, 128, 255]);
    let colormap = row.collect::<Vec<_>>().repeat(32);
    renderer
        .set_scene(SceneUpload {
            vertices: &vertices,
            indices: &[0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2],
            materials: &[SceneMaterial {
                width: width as u32,
                height: height as u32,
                texels: &texels,
                colors: None,
                drawn_size: Some([WIDTH as u32, HEIGHT as u32]),
                sky_projection,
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

fn headless() -> Option<Renderer> {
    // Fine enough that the pixel beside the middle is in the same column.
    let size = SurfaceSize::new(1280, 800);
    let mut renderer =
        match Renderer::new_headless(size, RendererSelection::Auto) {
            Ok(renderer) => renderer,
            Err(error) => {
                eprintln!("SKIPPED: no headless renderer: {error}");
                return None;
            }
        };
    eprintln!("drawn by {}", renderer.adapter());
    renderer.set_screen_blocks(12);
    Some(renderer)
}

/// A view of the middle of a column and a row, and its direction on the
/// ground.
fn looking_up() -> ([f32; 3], [f32; 2]) {
    let angle = (256.5 / 1024.0) * std::f32::consts::TAU;
    let forward = [angle.cos(), 0.353, -angle.sin()];
    (forward, [forward[0], forward[2]])
}

#[test]
fn a_transferred_sky_is_placed_turned_and_scrolled_as_its_reference() {
    let Some(mut renderer) = headless() else { return };
    let (forward, ahead) = looking_up();
    for (detail, mirrored, offsets) in [
        (1, true, [0.0, 0.0]),
        (1, false, [0.0, 0.0]),
        (1, true, [192.0, 8.0]),
        (3, false, [192.0, -24.0]),
    ] {
        let source = SkySource::Transferred { mirrored };
        let projection = SkyProjection { source, layer: None, front: None };
        upload(&mut renderer, detail, projection, offsets);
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

#[test]
fn a_defined_sky_lies_and_scrolls_as_its_reference_in_every_sky_mode() {
    let Some(mut renderer) = headless() else { return };
    let (forward, ahead) = looking_up();
    let transferred = SkySource::Transferred { mirrored: false };
    let texture = redlink_resources::LumpName::parse("CLOUDS").unwrap();
    let still =
        SkyLayer { texture, mid: 140.0, scroll: [0.0; 2], scale: [1.0; 2] };
    let scaled = SkyLayer { scale: [2.0, 1.25], ..still };
    let moving = SkyLayer { scroll: [4.0, -40.0], ..still };
    for (detail, layer) in [(1, still), (1, scaled), (1, moving), (3, moving)] {
        for source in [SkySource::None, SkySource::Map, transferred] {
            let projection =
                SkyProjection { source, layer: Some(layer), front: None };
            upload(&mut renderer, detail, projection, [0.0; 2]);
            for seconds in [0.0, 2.25, 4000.0] {
                renderer.set_sky_time(f64::from(seconds));
                let [column, row] =
                    defined_sky_texel(forward, ahead, &layer, seconds);
                // Line 271 shows a texture the other way round.
                let column =
                    if source == transferred { -column } else { column };
                let texel = [column, row].map(|at| at.floor() as i32);
                for (stretched, dynamic) in
                    [(false, false), (true, false), (false, true)]
                {
                    renderer.set_stretch_sky(stretched);
                    renderer.set_dynamic_sky(dynamic);
                    assert_eq!(
                        seen(&mut renderer, forward),
                        Some(color(texel)),
                        "{projection:?} after {seconds} s"
                    );
                }
            }
        }
    }
}

#[test]
fn a_sky_in_front_shows_the_other_through_its_holes_and_beyond_its_edges() {
    /// Shorter than the view, so that it ends in sight.
    const ROWS: i32 = 64;
    /// A column without coverage in every pattern.
    const HOLE: i32 = 5;
    let Some(mut renderer) = headless() else { return };
    let (forward, ahead) = looking_up();
    // The colours of the other sky from right to left, with index 0 at 15.
    let front_color = |[column, row]: [i32; 2]| color([15 - column, row]);
    let texels: Vec<_> = (0..WIDTH * ROWS)
        .flat_map(|texel| {
            let [column, row] = [texel % WIDTH, texel / WIDTH];
            let covered = column % PATTERN != HOLE;
            [front_color([column, row]), if covered { 255 } else { 0 }]
        })
        .collect();
    let texture = redlink_resources::LumpName::parse("CLOUDS").unwrap();
    let back =
        SkyLayer { texture, mid: 140.0, scroll: [0.0; 2], scale: [1.0; 2] };
    let ahead_texel = classic_sky_texel(forward, ahead);
    let [column, row] = ahead_texel.map(|at| at.floor() as i32);
    let behind = Some(color([column, row - 100 + 140]));
    // Where the sky in front would lie without its scrolling of `down`.
    for ([to_column, to_row], down, shown) in [
        ([3, 5], 0, true),
        ([HOLE, 5], 0, false),
        ([15, 16], 0, false),
        ([3, -1], 0, false),
        ([3, ROWS], 0, false),
        ([3, ROWS - 4], 10, true),
        ([3, ROWS + 2], -10, false),
    ] {
        let layer = SkyLayer {
            texture,
            mid: (to_row - row + 100) as f32,
            scroll: [(to_column - column) as f32, down as f32],
            scale: [1.0; 2],
        };
        let front = SkyFront {
            layer,
            width: WIDTH as u32,
            height: ROWS as u32,
            texels: &texels,
        };
        let projection = SkyProjection {
            source: SkySource::Map,
            layer: Some(back),
            front: Some(front),
        };
        upload(&mut renderer, 1, projection, [0.0; 2]);
        renderer.set_sky_time(1.0);
        let row = (to_row + down).rem_euclid(ROWS);
        let expected =
            if shown { Some(front_color([to_column, row])) } else { behind };
        assert_eq!(
            seen(&mut renderer, forward),
            expected,
            "column {to_column}, row {to_row}, moved down by {down}"
        );
        // Both can be replaced, as by fire.
        for (layer, rows, index, now) in [
            (MaterialLayer::Texture, HEIGHT, 201, shown.then_some(expected)),
            (MaterialLayer::SkyFront, ROWS, 202, None),
            (MaterialLayer::SkyFront, ROWS, 0, Some(Some(201))),
        ] {
            let texels = [index, 255].repeat((WIDTH * rows) as usize);
            renderer.set_material_texels(0, layer, &texels).unwrap();
            assert!(renderer.set_material_texels(0, layer, &[0; 2]).is_err());
            assert!(renderer.set_material_texels(1, layer, &texels).is_err());
            if let Some(now) = now {
                assert_eq!(seen(&mut renderer, forward), now);
            }
        }
    }
}
