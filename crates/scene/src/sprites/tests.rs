use super::decode::{
    Shown, SpriteDecoder, actor_sprite_frames, mirror_sprite_image,
    thing_sprite_frame,
};
use super::{
    OverheadView, SpriteFrame, SpriteImage, ThingFrame, WorldThingSprites,
    direction_index, frame_for_tick, sprite_in_view, world_position,
};
use crate::SectorColormaps;
use redlink_definitions::{ActorDefinition, GameDefinitions, State};
use redlink_engine::{
    CompatLevel, MapPoint, PlayerBody, PlayerCommand, RuntimeLevel, World,
};
use redlink_render::mesh::WaterView;
use redlink_render::{
    CameraPose, MaterialTexels, RenderError, Renderer, RendererSelection,
    SceneAssets, SurfaceSize,
};
use redlink_resources::{LumpName, ResourceStore, Translucency};

/// Full-surface 320x200 view.
const VIEW_TANGENTS_320_200: [f32; 2] = [1.2, 0.625];

/// The things of these tests stand in sectors without a colormap.
static NO_COLORMAPS: SectorColormaps = SectorColormaps::none();

#[test]
fn map_positions_flip_map_y_into_render_z() {
    assert_eq!(world_position(12.0, -7.0, 24.0), Some([12.0, 24.0, 7.0]));
}

#[test]
fn unrepresentable_map_positions_are_not_uploaded() {
    assert_eq!(world_position(f64::MAX, 0.0, 0.0), None);
}

#[test]
fn monster_rotations_follow_dooms_view_to_actor_angle_order() {
    assert_eq!(direction_index(90, 90.0), 0);
    assert_eq!(direction_index(90, 45.0), 7);
    assert_eq!(direction_index(90, 0.0), 6);
    assert_eq!(direction_index(90, 180.0), 2);
    assert_eq!(direction_index(90, 270.0), 4);
}

#[test]
fn mirrored_monster_images_reverse_texels_and_origin_offset() {
    let image = SpriteImage {
        texels: MaterialTexels {
            width: 3,
            height: 2,
            texels: vec![
                1, 255, 2, 255, 3, 255, 4, 255, 5, 255, 6, 255, 7, 255, 8, 255,
                9, 255, 10, 255, 11, 255, 12, 255,
            ],
            colors: Some((1..=6).map(|it| [it; 4]).collect()),
        },
        detailed: Some(MaterialTexels {
            width: 2,
            height: 1,
            texels: vec![20, 255, 21, 0],
            colors: None,
        }),
        offset: [1, 7],
    };
    let mirrored = mirror_sprite_image(&image).unwrap();
    assert_eq!(
        mirrored.texels.texels,
        [
            3, 255, 2, 255, 1, 255, 6, 255, 5, 255, 4, 255, 9, 255, 8, 255, 7,
            255, 12, 255, 11, 255, 10, 255,
        ]
    );
    let colors = mirrored.texels.colors.unwrap();
    assert_eq!(colors, [3, 2, 1, 6, 5, 4].map(|it| [it; 4]));
    assert_eq!(mirrored.detailed.unwrap().texels, [21, 0, 20, 255]);
    assert_eq!(mirrored.offset, [2, 7]);
}

#[test]
fn spawn_animation_uses_level_tics_and_loops_after_its_frame_durations() {
    let frame = |image, duration_tics, bright| SpriteFrame {
        images: [image; 8],
        duration_tics,
        bright,
        translucency: None,
    };
    let frames = [frame(3, 6, false), frame(8, 4, true)];
    let fallback = frame(1, 0, false);
    let at = |tics| frame_for_tick(&frames, fallback, tics);
    assert_eq!(at(0), frames[0]);
    assert_eq!(at(5), frames[0]);
    assert_eq!(at(6), frames[1]);
    assert_eq!(at(10), frames[0]);
    assert_eq!(frame_for_tick(&[], fallback, 10), fallback);
}

#[test]
fn world_sprite_culling_keeps_front_and_rejects_behind_camera() {
    let visible = sprite_in_view(
        [100.0, 0.0, 0.0],
        32,
        48,
        [16, 48],
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        VIEW_TANGENTS_320_200,
    );
    let behind = sprite_in_view(
        [-100.0, 0.0, 0.0],
        32,
        48,
        [16, 48],
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        VIEW_TANGENTS_320_200,
    );
    assert!(visible);
    assert!(!behind);
}

#[test]
fn world_sprite_culling_follows_the_view_tangents() {
    let in_view = |view_tangents| {
        sprite_in_view(
            [100.0, -8.0, 157.0],
            16,
            16,
            [8, 16],
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            view_tangents,
        )
    };
    assert!(!in_view([1.364, 0.767]));
    assert!(in_view([1.624, 0.767]));
}

#[test]
fn world_sprite_culling_accounts_for_billboard_size_and_picture_offset() {
    let partly_visible = sprite_in_view(
        [100.0, 0.0, 150.0],
        256,
        128,
        [128, 128],
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        VIEW_TANGENTS_320_200,
    );
    let outside = sprite_in_view(
        [100.0, 0.0, 150.0],
        16,
        16,
        [0, 16],
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        VIEW_TANGENTS_320_200,
    );
    assert!(partly_visible);
    assert!(!outside);
}

#[test]
fn actor_sprite_frames_cover_every_state_once_in_state_order() {
    let frames = actor_sprite_frames(
        GameDefinitions::builtin(),
        redlink_definitions::actors::ActorClass::ZombieMan,
    );
    let (gibs, own) = frames.split_last().unwrap();
    let letters: String = own.iter().map(|(_, frame)| *frame).collect();
    assert_eq!(letters, "ABCDEFGHIJKLMNOPQRSTU");
    assert!(own.iter().all(|(sprite, _)| *sprite == "POSS"));
    assert_eq!(*gibs, ("POL5", 'A'));
}

#[test]
fn a_dropped_weapon_needs_no_pictures_of_the_one_in_hand() {
    let game = GameDefinitions::builtin();
    let shotgun = redlink_definitions::actors::ActorClass::Shotgun;
    assert_eq!(actor_sprite_frames(game, shotgun), [("SHOT", 'A')]);
}

#[test]
fn things_without_states_draw_their_map_thing_picture() {
    let game = GameDefinitions::builtin();
    assert_eq!(thing_sprite_frame(game, 2007), Some(("CLIP", 'A')));
    assert_eq!(thing_sprite_frame(game, 2014), Some(("BON1", 'A')));
}

/// A 90 degree view from the map's origin, pitched up by `degrees`.
fn overhead_view(degrees: f32) -> OverheadView {
    let (height, north) = degrees.to_radians().sin_cos();
    OverheadView::new(&ThingFrame {
        camera: redlink_render::CameraPose {
            position: [0.0; 3],
            forward: [0.0, height, -north],
        },
        view_tangents: [1.0, 0.75],
        water_view: WaterView::Between,
        plane_heights: &[],
        sector_lights: &[],
        sector_colormaps: &NO_COLORMAPS,
        interpolation_alpha: 1.0,
    })
}

#[test]
fn the_overhead_view_spans_the_screen_and_what_reaches_into_it() {
    let view = overhead_view(0.0);
    let at = |x, y| MapPoint { x, y };
    assert!(view.may_see(at(0.0, 500.0), 0.0));
    assert!(view.may_see(at(-490.0, 500.0), 0.0));
    assert!(!view.may_see(at(-510.0, 500.0), 0.0));
    assert!(view.may_see(at(-510.0, 500.0), 10.0));
    assert!(!view.may_see(at(0.0, -100.0), 50.0));
}

#[test]
fn a_pitched_view_spans_more_of_the_map() {
    let beside = MapPoint { x: 700.0, y: 500.0 };
    assert!(!overhead_view(0.0).may_see(beside, 0.0));
    assert!(overhead_view(30.0).may_see(beside, 0.0));
    assert!(overhead_view(-30.0).may_see(beside, 0.0));
    let behind = MapPoint { x: 0.0, y: -500.0 };
    assert!(!overhead_view(30.0).may_see(behind, 0.0));
    assert!(overhead_view(80.0).may_see(behind, 0.0));
}

/// A WAD of 1 by 1 sprite pictures and a palette.
fn sprite_wad(names: &[&str]) -> Vec<u8> {
    let mut picture = Vec::new();
    for value in [1_i16, 1, 0, 0] {
        picture.extend(value.to_le_bytes());
    }
    picture.extend(12_u32.to_le_bytes());
    picture.extend([0, 1, 0, 7, 0, 0xff]);
    let mut lumps = vec![("PLAYPAL", vec![0; 768]), ("S_START", vec![])];
    lumps.extend(names.iter().map(|name| (*name, picture.clone())));
    lumps.push(("S_END", vec![]));
    wad_of(&lumps)
}

fn wad_of(lumps: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut directory = Vec::new();
    let mut data: Vec<u8> = Vec::new();
    for (name, bytes) in lumps {
        directory.extend((12 + data.len() as u32).to_le_bytes());
        directory.extend((bytes.len() as u32).to_le_bytes());
        let mut field = [0; 8];
        field[..name.len()].copy_from_slice(name.as_bytes());
        directory.extend(field);
        data.extend(bytes);
    }
    let mut wad = b"PWAD".to_vec();
    wad.extend((lumps.len() as u32).to_le_bytes());
    wad.extend((12 + data.len() as u32).to_le_bytes());
    wad.extend(data);
    wad.extend(directory);
    wad
}

#[test]
fn a_frame_that_lacks_a_rotation_shows_another_of_its_own() {
    let mut resources = ResourceStore::new();
    resources
        .mount_wad_bytes("test.wad", sprite_wad(&["XKELE2E8", "XKELE5"]))
        .unwrap();
    let (_, palette) = resources.decode_game_palettes().unwrap();
    let mut decoder =
        SpriteDecoder::new(GameDefinitions::builtin(), &resources, &palette);
    let found = decoder.rotations("XKEL", 'E', Shown::default()).unwrap();
    let [front, right, _, _, back, _, _, left] = found;
    assert_eq!(front, right);
    assert_ne!(back, right);
    assert_ne!(left, right);
    assert_eq!(decoder.images.len(), 3);
}

#[expect(dead_code, reason = "these tests need no player")]
mod room {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../engine/tests/support/room.rs"
    ));
}

/// The room's stimpack is the only thing `resources` has a picture for.
fn stimpack_only() -> (WorldThingSprites, RuntimeLevel) {
    let level = room::level().unwrap();
    (stimpack_sprites(&level), level)
}

fn stimpack_sprites(level: &RuntimeLevel) -> WorldThingSprites {
    sprites_of(level, &["STIMA0"])
}

fn sprites_of(level: &RuntimeLevel, names: &[&str]) -> WorldThingSprites {
    let mut resources = ResourceStore::new();
    resources.mount_wad_bytes("test.wad", sprite_wad(names)).unwrap();
    let (_, palette) = resources.decode_game_palettes().unwrap();
    WorldThingSprites::decode(&resources, level, &palette)
}

#[test]
fn a_thing_without_its_picture_leaves_the_others_in_place() {
    let (sprites, level) = stimpack_only();
    assert_eq!(sprites.images.len(), 1);
    assert_eq!(sprites.placements.len(), 1);
    let imp = level.actors().next().unwrap();
    assert_eq!(imp.type_id(), Some(3001));
}

fn headless_renderer() -> Option<Renderer<'static>> {
    Renderer::new_headless(SurfaceSize::new(64, 48), RendererSelection::Auto)
        .inspect_err(|error| {
            eprintln!("SKIPPED: no headless renderer: {error}")
        })
        .ok()
}

fn lit(rows: u32) -> SceneAssets {
    SceneAssets {
        materials: Vec::new(),
        high_resolution: Vec::new(),
        translucency: Vec::new(),
        skies: Vec::new(),
        colormap: vec![0; 256 * 4 * rows as usize],
        colormap_rows: rows,
        view_palettes: Vec::new(),
    }
}

#[test]
fn a_rejected_upload_or_placement_can_be_tried_again() {
    let Some(mut renderer) = headless_renderer() else { return };
    let (mut sprites, level) = stimpack_only();
    assert!(matches!(
        sprites.upload(&mut renderer, &lit(1)),
        Err(RenderError::InvalidWorldSpriteImage)
    ));
    sprites.upload(&mut renderer, &lit(32)).unwrap();

    // Looking south at the stimpack.
    let camera =
        CameraPose::from_map(0.0, 0.0, 8.0, -std::f64::consts::FRAC_PI_2, 0.0)
            .unwrap();
    let frame = |plane_heights| ThingFrame {
        camera,
        view_tangents: VIEW_TANGENTS_320_200,
        water_view: WaterView::Between,
        plane_heights,
        sector_lights: &[160, 160],
        sector_colormaps: &NO_COLORMAPS,
        interpolation_alpha: 1.0,
    };
    let unusable = [f32::NAN, 128.0, 0.0, 0.0];
    assert!(matches!(
        sprites.sync(&level, 0, frame(&unusable), &mut renderer),
        Err(RenderError::InvalidWorldSprite)
    ));
    let raised = [8.0, 128.0, 0.0, 0.0];
    sprites.sync(&level, 0, frame(&raised), &mut renderer).unwrap();
    assert_eq!(sprites.uploaded.len(), 1);
    assert_eq!(sprites.uploaded[0].floor_height, 8.0);
}

#[test]
fn a_still_thing_shows_the_side_the_camera_sees() {
    let Some(mut renderer) = headless_renderer() else { return };
    let level = room::level().unwrap();
    let mut sprites =
        sprites_of(&level, &["STIMA1", "STIMA2A8", "STIMA3A7", "STIMA5"]);
    assert_eq!(sprites.placements.len(), 1);
    let images = sprites.placements[0].images;
    sprites.upload(&mut renderer, &lit(32)).unwrap();
    // The stimpack lies at (0, -64) and faces east.
    for (x, y, looking, direction) in [
        (64.0, -64.0, 180.0_f64, 0),
        (0.0, 0.0, -90.0, 2),
        (-64.0, -64.0, 0.0, 4),
        (0.0, -120.0, 90.0, 6),
    ] {
        let angle = looking.to_radians();
        let frame = ThingFrame {
            camera: CameraPose::from_map(x, y, 8.0, angle, 0.0).unwrap(),
            view_tangents: VIEW_TANGENTS_320_200,
            water_view: WaterView::Between,
            plane_heights: &[0.0, 128.0, 0.0, 0.0],
            sector_lights: &[160, 160],
            sector_colormaps: &NO_COLORMAPS,
            interpolation_alpha: 1.0,
        };
        sprites.sync(&level, 0, frame, &mut renderer).unwrap();
        assert_eq!(sprites.uploaded.len(), 1);
        assert_eq!(sprites.uploaded[0].image, images[direction]);
    }
    assert_ne!(images[0], images[4]);
    assert_ne!(images[2], images[6]);
}

#[test]
fn a_loose_thing_is_drawn_where_its_actor_is() {
    let Some(mut renderer) = headless_renderer() else { return };
    let mut map = room::map();
    // The north wall moves what lies on the room's floor east.
    map.linedefs[1].special = 252;
    map.things.retain(|thing| thing.type_id != 3001);
    let profile = RuntimeLevel::start_profile(&map, CompatLevel::Boom);
    let options = Default::default();
    let level = RuntimeLevel::start(
        &map,
        profile,
        GameDefinitions::builtin(),
        &|_| None,
        &[],
        options,
        None,
    )
    .unwrap();
    let mut sprites = stimpack_sprites(&level);
    assert_eq!((sprites.placements.len(), sprites.loose.len()), (0, 1));
    sprites.upload(&mut renderer, &lit(32)).unwrap();

    let body = PlayerBody::spawn(&level).unwrap();
    let mut world = World::new(level, body);
    let south = -std::f64::consts::FRAC_PI_2;
    let camera = CameraPose::from_map(0.0, 64.0, 8.0, south, 0.0).unwrap();
    for tics in [0, 8] {
        for _ in 0..tics {
            world.tick(PlayerCommand::default(), false);
        }
        let frame = ThingFrame {
            camera,
            view_tangents: VIEW_TANGENTS_320_200,
            water_view: WaterView::Between,
            plane_heights: &[0.0, 128.0, 0.0, 0.0],
            sector_lights: &[160, 160],
            sector_colormaps: &NO_COLORMAPS,
            interpolation_alpha: 1.0,
        };
        sprites.sync(world.level(), 0, frame, &mut renderer).unwrap();
        let at = world.level().actors().next().unwrap().position();
        assert_eq!(at.x > 0.0, tics > 0);
        assert_eq!(sprites.uploaded.len(), 1);
        let expected = world_position(at.x, at.y, 0.0).unwrap();
        assert_eq!(sprites.uploaded[0].position, expected);
        assert_eq!(sprites.uploaded[0].light_level, 160);
    }
}

#[test]
fn a_thing_is_lit_by_the_planes_of_its_sector() {
    let mut map = room::map();
    // The north wall lights the ceiling of the closet by the room.
    map.linedefs[1].special = 261;
    map.linedefs[1].tag = 7;
    let profile = RuntimeLevel::start_profile(&map, CompatLevel::Boom);
    let options = Default::default();
    let level = RuntimeLevel::start(
        &map,
        profile,
        GameDefinitions::builtin(),
        &|_| None,
        &[],
        options,
        None,
    )
    .unwrap();
    let frame = ThingFrame {
        camera: CameraPose { position: [0.0; 3], forward: [0.0, 0.0, -1.0] },
        view_tangents: VIEW_TANGENTS_320_200,
        water_view: WaterView::Between,
        plane_heights: &[],
        sector_lights: &[100, 200],
        sector_colormaps: &NO_COLORMAPS,
        interpolation_alpha: 1.0,
    };
    let closet = level.tagged_sectors(7).next().unwrap();
    assert_eq!(frame.light_on_bodies(&level, closet), Some(150));
    let room = level.thing(level.things().next().unwrap().id).unwrap().sector;
    assert_eq!(frame.light_on_bodies(&level, room), Some(100));
}

/// The room with its imp and stimpack, after `change` to the game.
fn level_after(change: impl FnOnce(&mut GameDefinitions)) -> RuntimeLevel {
    let mut game = GameDefinitions::builtin().clone();
    change(&mut game);
    let map = room::map();
    let profile = RuntimeLevel::start_profile(&map, CompatLevel::Boom);
    RuntimeLevel::start(
        &map,
        profile,
        Box::leak(Box::new(game)),
        &|_| None,
        &[],
        Default::default(),
        None,
    )
    .unwrap()
}

/// How the imp and the stimpack of the room mix with what is behind them,
/// after `change` to the game.
fn translucencies(
    change: impl FnOnce(&mut GameDefinitions),
) -> Option<[Option<Translucency>; 2]> {
    let mut renderer = headless_renderer()?;
    let level = level_after(change);
    let mut resources = ResourceStore::new();
    let pictures = sprite_wad(&["STIMA0", "TROOA0"]);
    resources.mount_wad_bytes("test.wad", pictures).unwrap();
    // Shows only what is behind, in a palette of greys.
    let table = (0..=255).flat_map(|back| [back; 256]).collect();
    let greys = (0..=255).flat_map(|grey| [grey; 3]).collect();
    let lumps = [("GLASS", table), ("PLAYPAL", greys)];
    resources.mount_wad_bytes("table.wad", wad_of(&lumps)).unwrap();
    let (_, palette) = resources.decode_game_palettes().unwrap();
    let mut sprites = WorldThingSprites::decode(&resources, &level, &palette);
    sprites.upload(&mut renderer, &lit(32)).unwrap();
    // Both are southwest of the northeast corner.
    let angle = (-135.0_f64).to_radians();
    let frame = ThingFrame {
        camera: CameraPose::from_map(100.0, 100.0, 41.0, angle, 0.0).unwrap(),
        view_tangents: VIEW_TANGENTS_320_200,
        water_view: WaterView::Between,
        plane_heights: &[0.0, 128.0, 0.0, 0.0],
        sector_lights: &[160, 160],
        sector_colormaps: &NO_COLORMAPS,
        interpolation_alpha: 1.0,
    };
    sprites.sync(&level, 0, frame, &mut renderer).unwrap();
    // The things that lie still come first.
    let [stimpack, imp] = sprites.uploaded[..] else {
        panic!("saw {:?}", sprites.uploaded);
    };
    Some([imp.translucency, stimpack.translucency])
}

/// Marks the thing with this editor number translucent.
fn make_translucent(game: &mut GameDefinitions, editor_number: u16) {
    change_thing(game, editor_number, |thing| thing.flags.translucent = true);
}

fn change_thing(
    game: &mut GameDefinitions,
    editor_number: u16,
    change: impl FnOnce(&mut ActorDefinition),
) {
    let number = (1..200)
        .find(|&it| {
            game.thing(it).unwrap().editor_number == Some(editor_number)
        })
        .unwrap();
    let mut thing = *game.thing(number).unwrap();
    change(&mut thing);
    game.replace_thing(number, thing);
}

#[test]
fn things_with_the_translucent_flag_mix_with_what_is_behind_them() {
    let usual = Some(Translucency::default());
    let Some(solid) = translucencies(|_| {}) else { return };
    assert_eq!(solid, [None, None]);
    let imp = translucencies(|game| make_translucent(game, 3001));
    assert_eq!(imp, Some([usual, None]));
    let stimpack = translucencies(|game| make_translucent(game, 2011));
    assert_eq!(stimpack, Some([None, usual]));
}

/// Lets the first frame of the thing with this editor number name `table`.
fn name_table(game: &mut GameDefinitions, editor_number: u16, table: &str) {
    let spawn = game.map_thing(editor_number).unwrap().states.spawn;
    let translucency = Some(LumpName::parse(table).unwrap());
    let state = State { translucency, ..*game.state(spawn).unwrap() };
    game.replace_state(spawn, state);
}

#[test]
fn a_frame_mixes_as_the_table_it_names_says() {
    let glass = Some(Translucency { front: 0.0, back: 1.0 });
    let both = translucencies(|game| {
        make_translucent(game, 3001);
        name_table(game, 3001, "GLASS");
        name_table(game, 2011, "GLASS");
    });
    let Some(both) = both else { return };
    assert_eq!(both, [glass; 2]);
    // One that is missing counts as the usual one.
    let missing = translucencies(|game| name_table(game, 2011, "NOTHING"));
    assert_eq!(missing, Some([None, Some(Translucency::default())]));
}

#[test]
fn things_of_one_sprite_show_it_in_the_colors_each_names() {
    // Tables that turn the pictures' color 7 into another one.
    let table = |color: u8| {
        let mut table: Vec<_> = (0..=u8::MAX).collect();
        table[7] = color;
        format!(
            "{{\"type\": \"translation\", \"version\": \"1.0.0\", \
             \"metadata\": {{}}, \"data\": {{\"table\": {table:?}}}}}"
        )
    };
    let mut resources = ResourceStore::new();
    let pictures = sprite_wad(&["TROOA0"]);
    resources.mount_wad_bytes("test.wad", pictures).unwrap();
    let lumps = [("PINK", table(8)), ("T_BROWN", table(9))]
        .map(|(name, text)| (name, text.into_bytes()));
    resources.mount_wad_bytes("colors.wad", wad_of(&lumps)).unwrap();
    let (_, palette) = resources.decode_game_palettes().unwrap();
    // The colors of the imp, and of a stimpack that looks like one.
    let colors = |change: fn(&mut ActorDefinition)| {
        let level = level_after(|game| {
            let looks = |game: &GameDefinitions, number| {
                game.map_thing(number).unwrap().states.spawn
            };
            let imp = *game.state(looks(game, 3001)).unwrap();
            let own = looks(game, 2011);
            game.replace_state(own, State { next: own, ..imp });
            change_thing(game, 3001, change);
        });
        let sprites = WorldThingSprites::decode(&resources, &level, &palette);
        let mut colors: Vec<_> =
            sprites.images.iter().map(|it| it.texels.texels[0]).collect();
        colors.sort_unstable();
        colors
    };
    assert_eq!(colors(|_| {}), [7]);
    assert_eq!(colors(|imp| imp.flags.player_colors = 2), [7, 9]);
    assert_eq!(
        colors(|imp| {
            imp.flags.player_colors = 2;
            imp.translation = LumpName::parse("PINK").ok();
        }),
        [7, 8]
    );
    // Without that table, they stay as they are.
    assert_eq!(
        colors(|imp| imp.translation = LumpName::parse("NONE").ok()),
        [7, 7]
    );
}
