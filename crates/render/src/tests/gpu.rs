//! GPU smoke tests: build what the renderer builds on whatever adapter the
//! environment offers. Shader and layout mismatches surface only when wgpu
//! creates a pipeline, which naga validation alone cannot catch.
//!
//! Without an adapter or device (for example on a headless machine without
//! a software rasterizer) the test reports that it was skipped and passes;
//! that is a missing capability of the environment, not a passed check.

use crate::backend::{RendererBackend, webgl2};
use crate::screen::ScreenTarget;
use crate::view::{PixelRect, scene_view_tangents};
use crate::{DEFAULT_FIELD_OF_VIEW_DEGREES, SurfaceSize};
use crate::{
    DevicePipelines, ScreenFlash, ScreenImage, ScreenShade, ScreenSprite,
    WorldSprite, WorldSpriteImage,
};

fn device_and_queue() -> Option<(wgpu::Device, wgpu::Queue, wgpu::Backend)> {
    pollster::block_on(async {
        let instance = wgpu::Instance::new(
            wgpu::InstanceDescriptor::new_without_display_handle_from_env(),
        );
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions::default())
            .await
            .ok()?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("Redlink GPU smoke test"),
                required_features: adapter.features()
                    & crate::scene::GpuCullingPipeline::FEATURE,
                required_limits: wgpu::Limits::default(),
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
                memory_hints: wgpu::MemoryHints::Performance,
                trace: wgpu::Trace::Off,
            })
            .await
            .ok()?;
        Some((device, queue, adapter.get_info().backend))
    })
}

#[test]
fn every_renderer_pipeline_builds_on_an_available_adapter() {
    let Some((device, _, backend)) = device_and_queue() else {
        eprintln!("SKIPPED: no GPU adapter or device is available");
        return;
    };
    // wgpu reports validation errors by panicking, which fails the test.
    for format in
        [wgpu::TextureFormat::Bgra8UnormSrgb, wgpu::TextureFormat::Rgba8Unorm]
    {
        let mut pipelines = DevicePipelines::new_for_backend(
            &device,
            format,
            RendererBackend::from_wgpu(backend),
        );
        pipelines
            .map
            .set_surface_format(&device, wgpu::TextureFormat::Bgra8Unorm);
        pipelines.visibility.configure(&device, Some(4), (64, 48));
        pipelines.screen.set_surface_format(&device, format);
    }
}

#[test]
fn screen_images_upload_and_validate_on_an_available_adapter() {
    let Some((device, queue, backend)) = device_and_queue() else {
        eprintln!("SKIPPED: no GPU adapter or device is available");
        return;
    };
    let format = wgpu::TextureFormat::Bgra8UnormSrgb;
    let mut screen = DevicePipelines::new_for_backend(
        &device,
        format,
        RendererBackend::from_wgpu(backend),
    )
    .screen;
    let texels = [7, 255, 9, 0];
    let image = ScreenImage {
        width: 2,
        height: 1,
        texels: &texels,
        colors: None,
        drawn_size: None,
    };
    let palette = [0; 1024];
    screen.set_images(&device, &queue, &[image], &palette, None).unwrap();
    let sprite = ScreenSprite {
        image: 0,
        position: [10.0, 20.0],
        scale: [1.0, 1.0],
        shade: ScreenShade::Plain,
        framed: false,
        part: None,
    };
    screen.set_sprites(&device, &queue, &[sprite]).unwrap();
    assert!(screen.has_sprites());
    let unlit_palette =
        ScreenSprite { shade: ScreenShade::Colormap(0), ..sprite };
    assert!(screen.set_sprites(&device, &queue, &[unlit_palette]).is_err());
    assert!(screen.set_palette(&queue, &[255; 1024]).is_ok());
    assert!(screen.set_palette(&queue, &[255; 2048]).is_err());
    let unknown = ScreenSprite { image: 1, ..sprite };
    assert!(screen.set_sprites(&device, &queue, &[unknown]).is_err());
    let mirrored = ScreenSprite { scale: [-1.0, 1.0], ..sprite };
    assert!(screen.set_sprites(&device, &queue, &[mirrored]).is_ok());
    let flat = ScreenSprite { scale: [0.0, 1.0], ..sprite };
    assert!(screen.set_sprites(&device, &queue, &[flat]).is_err());
    let upside_down = ScreenSprite { scale: [1.0, -1.0], ..sprite };
    assert!(screen.set_sprites(&device, &queue, &[upside_down]).is_err());
    let short = ScreenImage { texels: &texels[..3], ..image };
    assert!(
        screen.set_images(&device, &queue, &[short], &palette, None).is_err()
    );
    assert!(
        screen
            .set_images(&device, &queue, &[image], &palette[..4], None)
            .is_err()
    );
}

#[test]
fn screen_flash_toggles_the_blended_effect_on_an_available_adapter() {
    let Some((device, queue, backend)) = device_and_queue() else {
        eprintln!("SKIPPED: no GPU adapter or device is available");
        return;
    };
    let mut screen = DevicePipelines::new_for_backend(
        &device,
        wgpu::TextureFormat::Bgra8UnormSrgb,
        RendererBackend::from_wgpu(backend),
    )
    .screen;
    screen
        .set_flash(
            &queue,
            ScreenFlash { color: [1.0, 0.6, 0.1], strength: 0.2 },
        )
        .unwrap();
    assert!(screen.has_draw_work());
    assert!(screen.set_flash(&queue, ScreenFlash::default()).is_ok());
    assert!(!screen.has_draw_work());
    assert!(
        screen
            .set_flash(
                &queue,
                ScreenFlash { color: [1.0, 0.0, 0.0], strength: f32::NAN },
            )
            .is_err()
    );
}

#[test]
fn world_sprite_images_and_instances_upload_on_an_available_adapter() {
    let Some((device, queue, backend)) = device_and_queue() else {
        eprintln!("SKIPPED: no GPU adapter or device is available");
        return;
    };
    let mut sprites = DevicePipelines::new_for_backend(
        &device,
        wgpu::TextureFormat::Bgra8UnormSrgb,
        RendererBackend::from_wgpu(backend),
    )
    .world_sprites;
    let format = wgpu::TextureFormat::Bgra8UnormSrgb;
    let mut copy = crate::fuzz::SceneCopy::new(&device, format);
    sprites.set_fuzz(&device, format, Some(&copy.layout));
    let texels = [17, 255];
    let image = WorldSpriteImage {
        width: 1,
        height: 1,
        offset: [0, 1],
        texels: &texels,
        colors: None,
        drawn_size: None,
    };
    let colormap = vec![0; 256 * 32 * 4];
    sprites.set_images(&device, &queue, &[image], &colormap, 32, None).unwrap();
    sprites
        .set_sprites(
            &device,
            &queue,
            &[
                WorldSprite {
                    image: 0,
                    position: [1.0, 2.0, 3.0],
                    floor_height: 0.0,
                    light_level: 160,
                    colormap: 0,
                    fuzz: true,
                    translucency: None,
                },
                WorldSprite {
                    image: 0,
                    position: [1.0, 2.0, 3.0],
                    floor_height: 0.0,
                    light_level: 160,
                    colormap: 0,
                    fuzz: false,
                    translucency: None,
                },
            ],
        )
        .unwrap();
    assert!(sprites.has_fuzz());
    sprites
        .update_camera(
            &queue,
            [0.0, 1.0, 0.0],
            [1.0, 0.0, 0.0],
            0,
            None,
            scene_view_tangents(
                SurfaceSize::new(64, 48),
                11,
                DEFAULT_FIELD_OF_VIEW_DEGREES,
                64,
                48,
            ),
        )
        .unwrap();
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("World sprite smoke-test target"),
        size: wgpu::Extent3d {
            width: 64,
            height: 48,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Bgra8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let target_view =
        target.create_view(&wgpu::TextureViewDescriptor::default());
    let depth = crate::scene::create_depth_target(&device, 64, 48);
    let mut encoder =
        device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("World sprite smoke-test encoder"),
        });
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("World sprite smoke-test pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target_view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(
                wgpu::RenderPassDepthStencilAttachment {
                    view: &depth.view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                },
            ),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        sprites.draw(&mut pass, false);
    }
    copy.capture(&device, &queue, &mut encoder, &target);
    sprites.draw_fuzz(
        &mut encoder,
        &target_view,
        &depth.view,
        PixelRect::whole(64, 48),
        copy.bind_group().unwrap(),
    );
    queue.submit([encoder.finish()]);
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
}

#[test]
fn webgl2_scene_shader_uses_uniform_tables() {
    use wgpu::naga::{front::wgsl, valid};
    let shader = webgl2::scene_shader();
    assert!(shader.contains("var<uniform> plane_height_table"));
    assert!(shader.contains("var<uniform> sector_light_table"));
    assert!(shader.contains("var<uniform> texture_scroll_table"));
    assert!(!shader.contains("var<storage, read>"));
    let module = wgsl::parse_str(&shader).unwrap();
    valid::Validator::new(
        valid::ValidationFlags::all(),
        valid::Capabilities::empty(),
    )
    .validate(&module)
    .unwrap();
}

#[test]
fn webgl2_tables_pack_four_values_per_uniform_vector() {
    let floats = webgl2::pack(&[1.0_f32, 2.0, 3.0, 4.0, 5.0]);
    assert_eq!(floats.len(), webgl2::MAX_TABLE_VALUES / 4);
    assert_eq!(floats.first(), Some(&[1.0, 2.0, 3.0, 4.0]));
    assert_eq!(floats.get(1), Some(&[5.0, 0.0, 0.0, 0.0]));

    let ints = webgl2::pack(&[6_i32, 7, 8, 9, 10]);
    assert_eq!(ints.first(), Some(&[6, 7, 8, 9]));
    assert_eq!(ints.get(1), Some(&[10, 0, 0, 0]));
}

#[test]
fn webgl2_table_updates_clear_old_values() {
    let mut packed = webgl2::pack(&[1.0_f32, 2.0, 3.0, 4.0, 5.0]);
    webgl2::update(&mut packed, &[9.0]);
    assert_eq!(packed.first(), Some(&[9.0, 0.0, 0.0, 0.0]));
    assert_eq!(packed.get(1), Some(&[0.0, 0.0, 0.0, 0.0]));
}

#[test]
fn a_fuzz_weapon_draws_over_the_scene_copy_on_an_available_adapter() {
    let Some((device, queue, backend)) = device_and_queue() else {
        eprintln!("SKIPPED: no GPU adapter or device is available");
        return;
    };
    let format = wgpu::TextureFormat::Bgra8UnormSrgb;
    let mut screen = DevicePipelines::new_for_backend(
        &device,
        format,
        RendererBackend::from_wgpu(backend),
    )
    .screen;
    let mut copy = crate::fuzz::SceneCopy::new(&device, format);
    screen.set_fuzz(&device, format, Some(&copy.layout));
    let texels = [7, 255, 9, 0];
    let image = ScreenImage {
        width: 2,
        height: 1,
        texels: &texels,
        colors: None,
        drawn_size: None,
    };
    screen.set_images(&device, &queue, &[image], &[0; 1024], None).unwrap();
    let sprite = ScreenSprite {
        image: 0,
        position: [10.0, 20.0],
        scale: [1.0, 1.0],
        shade: ScreenShade::Plain,
        framed: false,
        part: None,
    };
    let fuzz = ScreenSprite { shade: ScreenShade::Fuzz, ..sprite };
    screen.set_sprites(&device, &queue, &[sprite, fuzz, sprite]).unwrap();
    assert!(screen.has_fuzz());
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Screen fuzz smoke-test target"),
        size: wgpu::Extent3d {
            width: 64,
            height: 48,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder =
        device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Screen fuzz smoke-test encoder"),
        });
    copy.capture(&device, &queue, &mut encoder, &target);
    screen.record_pass(
        &queue,
        &mut encoder,
        &ScreenTarget {
            view: &view,
            size: SurfaceSize::new(64, 48),
            bordered: None,
            scene_copy: copy.bind_group(),
            map: None,
            format: wgpu::TextureFormat::Rgba8Unorm,
        },
        None,
    );
    queue.submit([encoder.finish()]);
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
}

#[test]
fn a_wipe_shows_the_new_screen_above_each_melted_column() {
    let Some((device, queue, _)) = device_and_queue() else {
        eprintln!("SKIPPED: no GPU adapter or device is available");
        return;
    };
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let (width, height) = (64, 48);
    let mut wipe = crate::wipe::Wipe::new(&device, format);
    let start =
        crate::wipe::Wipe::start_target(&device, format, (width, height));
    let target =
        crate::wipe::Wipe::start_target(&device, format, (width, height));
    let mut encoder =
        device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Wipe test encoder"),
        });
    for (texture, color) in
        [(&start, wgpu::Color::RED), (&target, wgpu::Color::BLUE)]
    {
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Wipe test clear"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(color),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }
    wipe.set_start(start);
    // The right column has melted 100 of 200 rows: half the height.
    wipe.set_columns(&device, &queue, &[0.0, 100.0], (width, height));
    let oversized =
        vec![0.0; device.limits().max_texture_dimension_2d as usize + 1];
    wipe.set_columns(&device, &queue, &oversized, (width, height));
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    wipe.record(&mut encoder, &view);
    let row_bytes = 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Wipe test readback"),
        size: u64::from(row_bytes * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row_bytes),
                rows_per_image: None,
            },
        },
        target.size(),
    );
    queue.submit([encoder.finish()]);
    readback.map_async(wgpu::MapMode::Read, .., |result| result.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let texels = readback.get_mapped_range(..).unwrap().to_vec();
    let red_at =
        |x: u32, y: u32| texels.get((y * row_bytes + x * 4) as usize).copied();
    assert_eq!(red_at(10, 2), Some(255), "the left column has not moved");
    assert_eq!(red_at(50, 20), Some(0), "the new screen shows above");
    assert_eq!(red_at(50, 30), Some(255), "the old screen slid below");
}

/// The colormap row the world sprite shader picks for a sprite in light
/// `light_level` at `depth` units straight ahead, read back from a target
/// whose colormap encodes each row in its red channel. The target is sRGB,
/// as the window is, so a palette colour must come back unchanged. The sprite's
/// colormap starts at `first_row`, and `fixed` is that of the view.
fn world_sprite_row(
    light_level: i32,
    depth: f32,
    first_row: u32,
    fixed: Option<u32>,
) -> Option<u8> {
    let (device, queue, backend) = device_and_queue()?;
    let format = wgpu::TextureFormat::Bgra8UnormSrgb;
    let mut sprites = DevicePipelines::new_for_backend(
        &device,
        format,
        RendererBackend::from_wgpu(backend),
    )
    .world_sprites;
    // Large enough to cover the middle pixel at every tested depth.
    let texels = [[1, 255]; 256 * 256].concat();
    let image = WorldSpriteImage {
        width: 256,
        height: 256,
        offset: [128, 256],
        texels: &texels,
        colors: None,
        drawn_size: None,
    };
    let colormap: Vec<u8> = (0..64_u8)
        .flat_map(|row| (0..256).flat_map(move |_| [row * 4, 0, 0, 255]))
        .collect();
    sprites.set_images(&device, &queue, &[image], &colormap, 64, None).unwrap();
    let sprite = WorldSprite {
        image: 0,
        position: [depth, -127.0, 0.0],
        floor_height: 0.0,
        light_level,
        colormap: first_row,
        fuzz: false,
        translucency: None,
    };
    sprites.set_sprites(&device, &queue, &[sprite]).unwrap();
    let (width, height) = (64, 48);
    sprites
        .update_camera(
            &queue,
            [0.0, 128.0, 0.0],
            [1.0, 0.0, 0.0],
            0,
            fixed,
            scene_view_tangents(
                SurfaceSize::new(width, height),
                11,
                DEFAULT_FIELD_OF_VIEW_DEGREES,
                width,
                height,
            ),
        )
        .unwrap();
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Sprite light test target"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    let depth_target =
        crate::scene::create_depth_target(&device, width, height);
    let mut encoder =
        device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Sprite light test encoder"),
        });
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Sprite light test pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(
                wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_target.view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                },
            ),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        sprites.draw(&mut pass, false);
    }
    let row_bytes = 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Sprite light test readback"),
        size: u64::from(row_bytes * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row_bytes),
                rows_per_image: None,
            },
        },
        target.size(),
    );
    queue.submit([encoder.finish()]);
    readback.map_async(wgpu::MapMode::Read, .., |result| result.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let texels = readback.get_mapped_range(..).ok()?.to_vec();
    // Blue, green, red, alpha: the red byte of the middle pixel.
    let red =
        texels.get((height / 2 * row_bytes + width / 2 * 4 + 2) as usize)?;
    Some(red / 4)
}

#[test]
fn world_sprites_fade_with_distance_as_the_original_scale_light() {
    if device_and_queue().is_none() {
        eprintln!("SKIPPED: no GPU adapter or device is available");
        return;
    }
    // Light 160 starts at row 20; the original subtracts half of
    // min(2560 / depth, 47).
    for (depth, row) in [(40.0, 0), (100.0, 8), (400.0, 17), (2000.0, 20)] {
        let seen = world_sprite_row(160, depth, 0, None);
        assert_eq!(seen, Some(row), "depth {depth}");
        // The same light in the colormap of a sector.
        let seen = world_sprite_row(160, depth, 32, None);
        assert_eq!(seen, Some(32 + row), "depth {depth}");
    }
    // A power replaces that colormap, too.
    assert_eq!(world_sprite_row(160, 400.0, 32, Some(1)), Some(1));
}

#[test]
fn a_headless_renderer_takes_a_screenshot_of_its_frame() {
    let mut renderer = match crate::Renderer::new_headless(
        SurfaceSize::new(8, 6),
        crate::RendererSelection::Auto,
    ) {
        Ok(renderer) => renderer,
        Err(error) => {
            eprintln!("SKIPPED: no headless renderer: {error}");
            return;
        }
    };

    let shot = renderer.screenshot().unwrap();

    assert_eq!((shot.width, shot.height), (8, 6));
    assert_eq!(shot.rgba.len(), 8 * 6 * 4);
    let (pixels, _) = shot.rgba.as_chunks::<4>();
    assert!(pixels.iter().all(|pixel| *pixel == pixels[0]));
    assert_eq!(pixels[0][3], 255);

    renderer.set_transparent_background(true);
    let shot = renderer.screenshot().unwrap();
    let (pixels, _) = shot.rgba.as_chunks::<4>();
    assert!(pixels.iter().all(|pixel| pixel[3] == 0));
    assert!(matches!(
        renderer.draw(|| {}),
        Ok(crate::FrameStatus::Unavailable)
    ));
}

#[test]
fn headless_capture_shows_the_start_and_replacement_during_a_melt() {
    for size in [SurfaceSize::new(320, 240), SurfaceSize::new(426, 240)] {
        let mut renderer = match crate::Renderer::new_headless(
            size,
            crate::RendererSelection::Auto,
        ) {
            Ok(renderer) => renderer,
            Err(error) => {
                eprintln!("SKIPPED: no headless renderer: {error}");
                return;
            }
        };
        let start = renderer.screenshot().unwrap();
        renderer.capture_wipe_start();
        renderer.set_transparent_background(true);
        let replacement = renderer.screenshot().unwrap();
        assert_ne!(start.rgba, replacement.rgba);
        renderer.set_wipe(Some(&[0.0]));
        assert_eq!(renderer.screenshot_with_wipe().unwrap().rgba, start.rgba);

        renderer.set_wipe(Some(&[100.0]));
        let middle = renderer.screenshot_with_wipe().unwrap();
        assert_eq!(
            middle.rgba.first_chunk::<4>(),
            replacement.rgba.first_chunk::<4>()
        );
        assert_eq!(middle.rgba.last_chunk::<4>(), start.rgba.last_chunk::<4>());

        renderer.set_wipe(None);
        assert_eq!(
            renderer.screenshot_with_wipe().unwrap().rgba,
            replacement.rgba
        );
    }
}
