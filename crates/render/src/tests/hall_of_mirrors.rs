use crate::{
    BlendOrder, HeightLimit, RendererSelection, SceneBatch, SceneColormap,
    SceneMaterial, SceneUpload, SceneVertex, SurfaceKind, SurfaceSize,
};

type Renderer = crate::Renderer<'static>;

const DOWN: [f32; 3] = [0.01, -1.0, 0.0];
const UP: [f32; 3] = [0.01, 1.0, 0.0];

/// A wide red floor below the camera and nothing above it.
fn upload_floor(renderer: &mut Renderer) {
    let vertices = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(
        |[x, z]: [f32; 2]| SceneVertex {
            position: [x * 1024.0, 0.0, z * 1024.0],
            uv: [0.0, 0.0],
            height_plane: 0,
            height_limit: HeightLimit::None,
            texture_anchor: None,
            masked: None,
            light_sector: 0,
            colormap: None,
            surface: SurfaceKind::Plane,
            surface_id: None,
            scroll: crate::mesh::TextureScroll::default(),
        },
    );
    let colormap = [255, 0, 0, 255].repeat(256 * 32);
    renderer
        .set_scene(SceneUpload {
            vertices: &vertices,
            indices: &[0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2],
            materials: &[SceneMaterial {
                width: 1,
                height: 1,
                texels: &[0, 255],
                colors: None,
                drawn_size: None,
                sky_projection: Default::default(),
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
            plane_heights: &[0.0, 128.0],
            sector_lights: &[255],
            scroll_count: 0,
            colormap: SceneColormap { rows: 32, pixels: &colormap },
        })
        .unwrap();
}

fn look(renderer: &mut Renderer, forward: [f32; 3]) -> [u8; 4] {
    renderer.set_camera([0.0, 64.0, 0.0], forward, 0).unwrap();
    let shot = renderer.screenshot().unwrap();
    let (pixels, _) = shot.rgba.as_chunks::<4>();
    pixels[pixels.len() / 2]
}

#[test]
fn an_uncovered_pixel_keeps_the_last_frame_of_the_same_world_view() {
    const FLOOR: [u8; 4] = [255, 0, 0, 255];
    let mut renderer = match Renderer::new_headless(
        SurfaceSize::new(64, 48),
        RendererSelection::Auto,
    ) {
        Ok(renderer) => renderer,
        Err(error) => {
            eprintln!("SKIPPED: no headless renderer: {error}");
            return;
        }
    };
    renderer.set_screen_blocks(12);
    upload_floor(&mut renderer);
    assert_eq!(look(&mut renderer, DOWN), FLOOR);
    let background = look(&mut renderer, UP);
    assert_ne!(background, FLOOR, "off, the view is cleared");

    renderer.set_hall_of_mirrors(true);
    assert_eq!(look(&mut renderer, UP), background, "nothing drawn before");
    assert_eq!(look(&mut renderer, DOWN), FLOOR);
    assert_eq!(look(&mut renderer, UP), FLOOR);

    renderer.set_screen_blocks(11);
    assert_eq!(look(&mut renderer, UP), background, "a new view size");
    look(&mut renderer, DOWN);
    renderer.resize(SurfaceSize::new(32, 24));
    assert_eq!(look(&mut renderer, UP), background, "a new surface size");
    look(&mut renderer, DOWN);
    upload_floor(&mut renderer);
    assert_eq!(look(&mut renderer, UP), background, "a new level");

    look(&mut renderer, DOWN);
    renderer.set_transparent_background(true);
    assert_eq!(look(&mut renderer, UP)[3], 0, "uncovered pixels are found");
}
