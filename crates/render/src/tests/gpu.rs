//! GPU smoke tests: build what the renderer builds on whatever adapter the
//! environment offers. Shader and layout mismatches surface only when wgpu
//! creates a pipeline, which naga validation alone cannot catch.
//!
//! Without an adapter or device (for example on a headless machine without
//! a software rasterizer) the test reports that it was skipped and passes;
//! that is a missing capability of the environment, not a passed check.

use crate::{DevicePipelines, ScreenImage, ScreenSprite};

fn device() -> Option<wgpu::Device> {
    device_and_queue().map(|(device, _)| device)
}

fn device_and_queue() -> Option<(wgpu::Device, wgpu::Queue)> {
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
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
                memory_hints: wgpu::MemoryHints::Performance,
                trace: wgpu::Trace::Off,
            })
            .await
            .ok()?;
        Some((device, queue))
    })
}

#[test]
fn every_renderer_pipeline_builds_on_an_available_adapter() {
    let Some(device) = device() else {
        eprintln!("SKIPPED: no GPU adapter or device is available");
        return;
    };
    // wgpu reports validation errors by panicking, which fails the test.
    for format in
        [wgpu::TextureFormat::Bgra8UnormSrgb, wgpu::TextureFormat::Rgba8Unorm]
    {
        let mut pipelines = DevicePipelines::new(&device, format);
        pipelines
            .map
            .set_surface_format(&device, wgpu::TextureFormat::Bgra8Unorm);
        pipelines.visibility.configure(&device, Some(4), (64, 48));
        pipelines.screen.set_surface_format(&device, format);
    }
}

#[test]
fn screen_images_upload_and_validate_on_an_available_adapter() {
    let Some((device, queue)) = device_and_queue() else {
        eprintln!("SKIPPED: no GPU adapter or device is available");
        return;
    };
    let format = wgpu::TextureFormat::Bgra8UnormSrgb;
    let mut screen = DevicePipelines::new(&device, format).screen;
    let texels = [7, 255, 9, 0];
    let image = ScreenImage { width: 2, height: 1, texels: &texels };
    let palette = [0; 1024];
    screen.set_images(&device, &queue, &[image], &palette).unwrap();
    let sprite = ScreenSprite { image: 0, position: [10.0, 20.0] };
    screen.set_sprites(&device, &queue, &[sprite]).unwrap();
    assert!(screen.has_sprites());
    let unknown = ScreenSprite { image: 1, ..sprite };
    assert!(screen.set_sprites(&device, &queue, &[unknown]).is_err());
    let short = ScreenImage { texels: &texels[..3], ..image };
    assert!(screen.set_images(&device, &queue, &[short], &palette).is_err());
    assert!(
        screen.set_images(&device, &queue, &[image], &palette[..4]).is_err()
    );
}
