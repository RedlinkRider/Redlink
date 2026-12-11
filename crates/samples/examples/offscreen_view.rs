//! Draws the view from player one's start to a PPM file, with no window.
//!
//! `cargo run -p redlink-samples --example offscreen_view -- DOOM1.WAD E1M1 out.ppm`

use std::error::Error;
use std::io::Write;

use redlink_engine::{
    LevelOptions, PlayerBody, RuntimeLevel, SectorMovers, SimulationRate,
    SkillLevel, changing_floor_surfaces, movable_sectors, scrolling_sides,
};
use redlink_render::mesh::{TextureRules, build_map_scene};
use redlink_render::{
    Renderer, RendererSelection, SceneAssets, SceneSources, SurfaceSize,
};
use redlink_resources::{LumpName, ResourceStore};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let usage = "Usage: offscreen_view IWAD MAP OUT.ppm";
    let iwad = args.next().ok_or(usage)?;
    let map_name = args.next().ok_or(usage)?;
    let output_path = args.next().ok_or(usage)?;

    let add_ons: [&str; 0] = [];
    let (resources, _) = ResourceStore::mount_game(&iwad, &add_ons)?;
    let (palettes, palette) = resources.decode_game_palettes()?;
    let colormaps = resources.decode_game_colormaps()?;
    let flats = resources.decode_flats()?;
    let options =
        LevelOptions { skill: SkillLevel::default(), no_monsters: true };
    let loaded = RuntimeLevel::load(
        &resources,
        LumpName::parse(&map_name)?,
        &palette,
        options,
        &mut |_| {},
    )?;
    let (animated, switches) =
        resources.decode_texture_definitions(loaded.profile)?;
    let texture_rules = TextureRules::with_definitions(
        animated.as_deref(),
        switches.as_deref(),
    );
    let scene = build_map_scene(
        &loaded.map,
        &loaded.textures,
        &flats,
        &movable_sectors(&loaded.level),
        &texture_rules,
        &scrolling_sides(&loaded.level),
        &changing_floor_surfaces(&loaded.level),
    )?;
    let sources = SceneSources {
        textures: &loaded.textures,
        flats: &flats,
        palette: &palette,
        palettes: &palettes,
        colormaps: &colormaps,
    };
    let assets = SceneAssets::decode(&scene, sources)?;

    let movers = SectorMovers::new(&loaded.level, SimulationRate::DEFAULT);
    let mut plane_heights = Vec::new();
    movers.interpolated_plane_heights(&loaded.level, &mut plane_heights);
    let light_levels: Vec<_> =
        loaded.level.sectors().map(|sector| sector.light_level).collect();

    let player = PlayerBody::spawn(&loaded.level).map_err(|error| {
        format!("Could not find player one's start: {error:?}")
    })?;
    let (position, eye_height, yaw) = player.view_pose();
    // The renderer maps Doom's horizontal Y axis to negative Z.
    let camera_position =
        [position.x as f32, eye_height as f32, -position.y as f32];
    let camera_direction = [yaw.cos() as f32, 0.0, -yaw.sin() as f32];

    let view_palette =
        assets.view_palettes.first().ok_or("Missing view palette")?;
    let mut renderer = Renderer::new_headless(
        SurfaceSize::new(1280, 720),
        RendererSelection::Auto,
    )?;
    renderer.set_screen_blocks(12);
    renderer.upload_map_scene(
        &scene,
        &assets,
        &plane_heights,
        &light_levels,
    )?;
    renderer.set_palette(&view_palette.plain, &view_palette.lit)?;
    renderer.set_camera(camera_position, camera_direction, 0)?;
    let screenshot = renderer.screenshot()?;

    let mut ppm = std::io::BufWriter::new(std::fs::File::create(output_path)?);
    write!(ppm, "P6\n{} {}\n255\n", screenshot.width, screenshot.height)?;
    let (pixels, _) = screenshot.rgba.as_chunks::<4>();
    for &[red, green, blue, _alpha] in pixels {
        ppm.write_all(&[red, green, blue])?;
    }
    ppm.flush()?;
    Ok(())
}
