//! The colours translucent walls take in front of others and of sprites.

use std::collections::BTreeMap;

use redlink_resources::{MapNode, MapNodeChild, Translucency};

use crate::{
    BlendOrder, HeightLimit, RendererSelection, SceneBatch, SceneColormap,
    SceneMaterial, SceneUpload, SceneVertex, ScreenImage, ScreenShade,
    ScreenSprite, SurfaceKind, SurfaceSize, WorldSprite, WorldSpriteImage,
};

type Renderer = crate::Renderer<'static>;

/// Colour of each palette index in use.
const COLORS: [[u8; 3]; 5] =
    [[240, 240, 240], [200, 0, 0], [0, 200, 0], [0, 0, 200], [120, 60, 20]];
const SOUTH_WALL: usize = 0;
const RED: usize = 1;
const GREEN: usize = 2;
const NORTH_WALL: usize = 3;
const SPRITE: usize = 4;
const USUAL: Translucency = Translucency { front: 0.66, back: 0.34 };
/// The green wall glows.
const GLOW: Translucency = Translucency { front: 0.4, back: 0.8 };

/// Scene Z of each wall, by material. South is toward positive Z.
const WALLS: [f32; 4] = [-20.0, -60.0, -80.0, -100.0];
const BETWEEN: f32 = -70.0;

fn wall(z: f32) -> [SceneVertex; 4] {
    [[-1.0, 0.0], [1.0, 0.0], [1.0, 1.0], [-1.0, 1.0]].map(
        |[x, plane]: [f32; 2]| SceneVertex {
            position: [x * 256.0, 0.0, z],
            uv: [0.0; 2],
            height_plane: plane as u32,
            height_limit: HeightLimit::None,
            texture_anchor: None,
            masked: None,
            light_sector: 0,
            colormap: None,
            surface: SurfaceKind::Wall,
            surface_id: None,
            scroll: crate::mesh::TextureScroll::default(),
        },
    )
}

fn colormap() -> Vec<u8> {
    let mut row = vec![0; 256 * 4];
    for (index, [red, green, blue]) in COLORS.into_iter().enumerate() {
        row[index * 4..][..4].copy_from_slice(&[red, green, blue, 255]);
    }
    row.repeat(32)
}

/// Two translucent walls between two opaque ones, which show only from the
/// far side of the others.
fn upload(renderer: &mut Renderer) {
    let vertices: Vec<_> = WALLS.into_iter().flat_map(wall).collect();
    let (south, north) = ([0, 1, 2, 0, 2, 3], [0, 2, 1, 0, 3, 2]);
    // Each side of a wall is a batch, in the leaf that it faces.
    let sides = [
        (SOUTH_WALL, north),
        (RED, south),
        (RED, north),
        (GREEN, south),
        (GREEN, north),
        (NORTH_WALL, south),
    ];
    let mut indices = Vec::new();
    let mut batches = Vec::new();
    for (material, side) in sides {
        let base = material as u32 * 4;
        batches.push(SceneBatch {
            material,
            first_index: indices.len() as u32,
            index_count: side.len() as u32,
        });
        indices.extend(side.into_iter().map(|corner| base + corner));
    }
    let texels = [0, 1, 2, 3].map(|index| [index, 255]);
    let materials: Vec<_> = (0..)
        .zip(&texels)
        .map(|(index, texels)| SceneMaterial {
            width: 1,
            height: 1,
            texels,
            colors: None,
            drawn_size: None,
            sky_projection: Default::default(),
            cut_out: false,
            translucency: [RED, GREEN]
                .contains(&index)
                .then(|| shares_of(index)),
        })
        .collect();
    // Along each translucent wall, running east: south is on its right.
    let partition = |wall: usize, right, left| MapNode {
        x: 0,
        y: -WALLS[wall] as i32,
        dx: 64,
        dy: 0,
        right,
        left,
    };
    let leaf = MapNodeChild::Subsector;
    let nodes = [
        partition(GREEN, leaf(1), leaf(2)),
        partition(RED, leaf(0), MapNodeChild::Node(0)),
    ];
    let leaves = BTreeMap::from([(0, vec![1]), (1, vec![2, 3]), (2, vec![4])]);
    renderer
        .set_scene(SceneUpload {
            vertices: &vertices,
            indices: &indices,
            materials: &materials,
            batches: &batches,
            clusters: &[],
            blend_order: &BlendOrder::new(&nodes, &leaves),
            plane_heights: &[0.0, 128.0],
            sector_lights: &[255],
            scroll_count: 0,
            colormap: SceneColormap { rows: 32, pixels: &colormap() },
        })
        .unwrap();
}

/// The colour of surfaces given near to far, the last one opaque.
fn blended(near_to_far: &[usize]) -> [f32; 3] {
    mixed(near_to_far, shares_of)
}

/// How each surface mixes if it is translucent.
fn shares_of(surface: usize) -> Translucency {
    if surface == GREEN { GLOW } else { USUAL }
}

/// As [`blended`], with the shares of each surface.
fn mixed(
    near_to_far: &[usize],
    shares: impl Fn(usize) -> Translucency,
) -> [f32; 3] {
    let linear = |index: usize| {
        COLORS[index].map(|channel| (f32::from(channel) / 255.0).powf(2.2))
    };
    let (last, others) = near_to_far.split_last().unwrap();
    let mixed = others.iter().rev().fold(linear(*last), |behind, &index| {
        let over = linear(index);
        let Translucency { front, back } = shares(index);
        std::array::from_fn(|channel| {
            over[channel] * front + behind[channel] * back
        })
    });
    mixed.map(|channel| channel.powf(1.0 / 2.2) * 255.0)
}

fn assert_shows(renderer: &mut Renderer, near_to_far: &[usize]) {
    assert_color(renderer, blended(near_to_far), near_to_far);
}

fn assert_color(
    renderer: &mut Renderer,
    expected: [f32; 3],
    near_to_far: &[usize],
) {
    let shot = renderer.screenshot().unwrap();
    let (pixels, _) = shot.rgba.as_chunks::<4>();
    let middle = (shot.height / 2 * shot.width + shot.width / 2) as usize;
    let [red, green, blue, _] = pixels[middle].map(f32::from);
    let off = |(seen, expected): (f32, f32)| (seen - expected).abs() > 6.0;
    assert!(
        ![red, green, blue].into_iter().zip(expected).any(off),
        "{near_to_far:?}: saw {:?}, expected {expected:?}",
        [red, green, blue],
    );
}

#[test]
fn translucent_walls_blend_far_to_near_over_walls_and_sprites() {
    let size = SurfaceSize::new(64, 48);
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
    upload(&mut renderer);
    let (south, north) = ([0.0, 64.0, 0.0], [0.0, 64.0, -120.0]);
    renderer.set_camera(south, [0.0, 0.0, -1.0], 0).unwrap();
    assert_shows(&mut renderer, &[RED, GREEN, NORTH_WALL]);
    renderer.set_camera(north, [0.0, 0.0, 1.0], 0).unwrap();
    assert_shows(&mut renderer, &[GREEN, RED, SOUTH_WALL]);

    // A sprite between them hides the farther one and shows through the
    // nearer one.
    let texels = [SPRITE as u8, 255].repeat(32 * 64);
    let image = WorldSpriteImage {
        width: 32,
        height: 64,
        offset: [16, 64],
        texels: &texels,
        colors: None,
        drawn_size: None,
    };
    renderer.set_world_sprite_images(&[image], &colormap(), 32).unwrap();
    let sprite = WorldSprite {
        image: 0,
        position: [0.0, 32.0, BETWEEN],
        floor_height: 0.0,
        light_level: 255,
        colormap: 0,
        fuzz: false,
        translucency: None,
    };
    renderer.set_world_sprites(&[sprite]).unwrap();
    assert_shows(&mut renderer, &[GREEN, SPRITE]);
    renderer.set_camera(south, [0.0, 0.0, -1.0], 0).unwrap();
    assert_shows(&mut renderer, &[RED, SPRITE]);
    // One in front of both hides them.
    let near = WorldSprite { position: [0.0, 32.0, -40.0], ..sprite };
    renderer.set_world_sprites(&[near]).unwrap();
    assert_shows(&mut renderer, &[SPRITE]);

    // A translucent one takes its place among the walls, seen from either
    // side, and may glow.
    for own in [USUAL, GLOW] {
        let translucency = Some(own);
        let shares =
            |index| if index == SPRITE { own } else { shares_of(index) };
        let between = WorldSprite { translucency, ..sprite };
        let near = WorldSprite { translucency, ..near };
        for (sprite, from_south, from_north) in [
            (
                between,
                [RED, SPRITE, GREEN, NORTH_WALL],
                [GREEN, SPRITE, RED, SOUTH_WALL],
            ),
            (
                near,
                [SPRITE, RED, GREEN, NORTH_WALL],
                [GREEN, RED, SPRITE, SOUTH_WALL],
            ),
        ] {
            renderer.set_world_sprites(&[sprite]).unwrap();
            let views = [(south, -1.0, from_south), (north, 1.0, from_north)];
            for (eye, direction, seen) in views {
                renderer.set_camera(eye, [0.0, 0.0, direction], 0).unwrap();
                assert_color(&mut renderer, mixed(&seen, shares), &seen);
            }
        }
    }

    // So does a weapon in front of everything.
    renderer.set_world_sprites(&[]).unwrap();
    renderer.set_camera(south, [0.0, 0.0, -1.0], 0).unwrap();
    let texels = [SPRITE as u8, 255];
    let image = ScreenImage {
        width: 1,
        height: 1,
        texels: &texels,
        colors: None,
        drawn_size: None,
    };
    renderer.set_screen_images(&[image], &colormap()).unwrap();
    let weapon = ScreenSprite {
        image: 0,
        position: [0.0; 2],
        scale: [400.0, 200.0],
        shade: ScreenShade::Translucent(0, USUAL),
        framed: false,
        part: None,
    };
    renderer.set_screen_sprites(&[weapon]).unwrap();
    assert_shows(&mut renderer, &[SPRITE, RED, GREEN, NORTH_WALL]);
    // A status bar does the same with the plain palette.
    let shade = ScreenShade::PlainTranslucent(USUAL);
    renderer.set_screen_sprites(&[ScreenSprite { shade, ..weapon }]).unwrap();
    assert_shows(&mut renderer, &[SPRITE, RED, GREEN, NORTH_WALL]);
    let solid = ScreenSprite { shade: ScreenShade::Colormap(0), ..weapon };
    renderer.set_screen_sprites(&[solid]).unwrap();
    assert_shows(&mut renderer, &[SPRITE]);
}
