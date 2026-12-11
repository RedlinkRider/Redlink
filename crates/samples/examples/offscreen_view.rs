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
    let (iwad, map, out) = (
        args.next().ok_or("IWAD")?,
        args.next().ok_or("MAP")?,
        args.next().ok_or("OUT")?,
    );

    let (resources, _) = ResourceStore::mount_game(&iwad, &[] as &[&str])?;
    let (palettes, palette) = resources.decode_game_palettes()?;
    let colormaps = resources.decode_game_colormaps()?;
    let flats = resources.decode_flats()?;
    let options =
        LevelOptions { skill: SkillLevel::default(), no_monsters: true };
    let loaded = RuntimeLevel::load(
        &resources,
        LumpName::parse(&map)?,
        &palette,
        options,
        &mut |_| {},
    )?;
    let (animated, switches) =
        resources.decode_texture_definitions(loaded.profile)?;
    let scene = build_map_scene(
        &loaded.map,
        &loaded.textures,
        &flats,
        &movable_sectors(&loaded.level),
        &TextureRules::with_definitions(
            animated.as_deref(),
            switches.as_deref(),
        ),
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
    let (mut heights, lights) = (
        Vec::new(),
        loaded.level.sectors().map(|s| s.light_level).collect::<Vec<_>>(),
    );
    movers.interpolated_plane_heights(&loaded.level, &mut heights);

    let (at, eye, yaw) = PlayerBody::spawn(&loaded.level)
        .map_err(|e| format!("{e:?}"))?
        .view_pose();
    let palette_zero = assets.view_palettes.first().ok_or("no palette")?;
    let mut renderer = Renderer::new_headless(
        SurfaceSize::new(1280, 720),
        RendererSelection::Auto,
    )?;
    renderer.set_screen_blocks(12);
    renderer.upload_map_scene(&scene, &assets, &heights, &lights)?;
    renderer.set_palette(&palette_zero.plain, &palette_zero.lit)?;
    renderer.set_camera(
        [at.x as f32, eye as f32, -at.y as f32],
        [yaw.cos() as f32, 0.0, -yaw.sin() as f32],
        0,
    )?;
    let shot = renderer.screenshot()?;

    let mut file = std::io::BufWriter::new(std::fs::File::create(out)?);
    write!(file, "P6\n{} {}\n255\n", shot.width, shot.height)?;
    for pixel in shot.rgba.as_chunks::<4>().0 {
        file.write_all(&[pixel[0], pixel[1], pixel[2]])?;
    }
    Ok(())
}
