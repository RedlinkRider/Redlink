//! Draws the view from player one's start to a PPM file, with no window.
//!
//! `cargo run -p redlink-samples --example offscreen_view -- DOOM1.WAD E1M1 out.ppm`

// Error lets main return errors from different operations. Each ? passes a failure back to the caller.
use std::error::Error;
// Write supplies the methods for sending bytes to the output file and flushing its buffer.
use std::io::Write;

// The engine loads the playable level, tracks sector heights and supplies the player viewpoint.
use redlink_engine::{
    LevelOptions, PlayerBody, RuntimeLevel, SkillLevel, World,
    changing_floor_surfaces, movable_sectors, scrolling_sides,
};
// The mesh builder turns map geometry and texture rules into a scene the renderer can draw.
use redlink_render::mesh::{TextureRules, build_map_scene};
// SceneSources and SceneAssets prepare the artwork. The remaining types set up the renderer.
use redlink_render::{
    CameraPose, Renderer, RendererSelection, SceneAssets, SceneSources,
    SurfaceSize,
};
// ResourceStore opens and indexes WADs. LumpName represents a name in a WAD directory.
use redlink_resources::{LumpName, ResourceStore};

fn main() -> Result<(), Box<dyn Error>> {
    // Skip the program name. Each next() reads one argument; ok_or reports the usage if it is missing.
    let mut args = std::env::args().skip(1);
    let usage = "Usage: offscreen_view IWAD MAP OUT.ppm";
    let iwad = args.next().ok_or(usage)?;
    let map_name = args.next().ok_or(usage)?;
    let output_path = args.next().ok_or(usage)?;

    let (resources, _iwad_profile) = ResourceStore::mount_iwad(&iwad)?;
    // Palettes turn color indices into colors, colormaps provide shading, and flats cover floors and ceilings.
    let (palettes, palette) = resources.decode_game_palettes()?;
    let colormaps = resources.decode_game_colormaps()?;
    let flats = resources.decode_flats()?;
    // Decode the named map and the wall textures it uses.
    let loaded = resources.load_map(LumpName::parse(&map_name)?, &palette)?;
    // Choose the rules the map was made for, such as Doom 1.9 or Boom.
    let profile =
        RuntimeLevel::start_profile(&loaded.data, loaded.compat_level);
    // Read this game's switch textures: pressing a line that shows one exchanges it.
    let switches = resources.decode_switch_pairs(profile, &loaded.textures)?;
    // Start the map as a new game at the default skill without monsters.
    // The engine reads wall texture heights through the callback; the IWAD profile is not needed here.
    let options = LevelOptions {
        skill: SkillLevel::default(),
        no_monsters: true,
        ..LevelOptions::default()
    };
    let level = RuntimeLevel::start(
        &loaded.data,
        profile,
        &|name| loaded.textures.side_height(name),
        &switches,
        options,
        None,
    )?;
    // Read the animation definitions, which may be absent. The renderer takes the same switches as the engine.
    let animated = resources.decode_animated_definitions(level.profile())?;
    let texture_rules =
        TextureRules::with_definitions(animated.as_deref(), switches);
    // Tell the mesh builder which sectors can move, which walls scroll and which floors can change surface.
    let scene = build_map_scene(
        &loaded.map,
        &loaded.textures,
        &flats,
        &movable_sectors(&level),
        &texture_rules,
        &scrolling_sides(&level),
        &changing_floor_surfaces(&level),
    )?;
    // Collect the source artwork, then decode the assets the scene uses.
    let sources = SceneSources {
        textures: &loaded.textures,
        flats: &flats,
        palette: &palette,
        palettes: &palettes,
        colormaps: &colormaps,
    };
    let assets = SceneAssets::decode(&scene, sources)?;

    // Spawn player one, then start the world: the level with its sector movers and player.
    let player = PlayerBody::spawn(&level)?;
    let world = World::new(level, player);
    // The sector movers supply floor and ceiling heights.
    // The renderer also needs the light level of each sector.
    let mut plane_heights = Vec::new();
    world
        .movers()
        .interpolated_plane_heights(world.level(), &mut plane_heights);
    let light_levels: Vec<_> =
        world.level().sectors().map(|sector| sector.light_level).collect();

    // The player gives the starting position, eye height and facing angle (yaw).
    let (position, eye_height, yaw) = world.view_pose(1.0);
    // Convert the player's viewpoint to a renderer camera. Zero pitch looks straight ahead.
    let camera =
        CameraPose::from_map(position.x, position.y, eye_height, yaw, 0.0)?;

    // Use the first view palette for the normal game colors.
    let view_palette =
        assets.view_palettes.first().ok_or("Missing view palette")?;
    // Create a windowless render target of the requested size and let Redlink choose a graphics backend.
    let mut renderer = Renderer::new_headless(
        SurfaceSize::new(1280, 720),
        RendererSelection::Auto,
    )?;
    // At 11 screen blocks the scene fills the image, including the status bar area.
    renderer.set_screen_blocks(11);
    // Send the scene geometry, artwork, heights and lighting to the renderer.
    renderer.upload_map_scene(
        &scene,
        &assets,
        &plane_heights,
        &light_levels,
    )?;
    // Supply both the plain palette and its shaded colors.
    renderer.set_palette(&view_palette.plain, &view_palette.lit)?;
    // Place the camera at the start of the level, before any game tics have elapsed.
    let level_tics = 0;
    renderer.set_camera_pose(camera, level_tics)?;
    // Draw the view and read its pixels back into memory.
    let screenshot = renderer.screenshot()?;

    // Buffer the file writes. The P6 header gives the width, height and maximum channel value (255).
    let mut ppm = std::io::BufWriter::new(std::fs::File::create(output_path)?);
    write!(ppm, "P6\n{} {}\n255\n", screenshot.width, screenshot.height)?;
    // PPM stores RGB, so skip the alpha byte in each screenshot pixel.
    let (pixels, remainder) = screenshot.rgba.as_chunks::<4>();
    debug_assert!(remainder.is_empty());
    for &[red, green, blue, _alpha] in pixels {
        ppm.write_all(&[red, green, blue])?;
    }
    // Flush explicitly so a final write error reaches the caller.
    ppm.flush()?;
    Ok(())
}
