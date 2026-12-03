//! The running map as the renderer sees it: the scene, the simulation or
//! noclip camera driving it, the automap, and the renderer inputs they
//! change from frame to frame.

use redlink_engine::MapScene;
use redlink_render::{Renderer, ScreenSprite};

use crate::AppError;
use crate::automap::AutomapController;
use crate::controls::{InputState, RuntimeController};
use crate::frame_value::FrameValue;

pub(super) struct Session {
    pub(super) scene: Option<MapScene>,
    pub(super) runtime: Option<RuntimeController>,
    pub(super) automap: Option<AutomapController>,
    pub(super) plane_heights: FrameValue<f32>,
    pub(super) sector_lights: FrameValue<i32>,
    pub(super) batch_materials: FrameValue<usize>,
    /// Virtual-screen pictures placed this frame.
    pub(super) screen_sprites: FrameValue<ScreenSprite>,
}

impl Session {
    /// Advances the runtime by `elapsed` seconds of `input` and uploads
    /// what changed: the camera, plane heights, the automap, animated and
    /// switched materials, sector lights and screen sprites.
    pub(super) fn update(
        &mut self,
        input: &mut InputState,
        elapsed: f32,
        window_size: (u32, u32),
        renderer: &mut Renderer<'_>,
    ) -> Result<(), AppError> {
        if let Some(runtime) = &mut self.runtime {
            let use_requested = input.take_use_request();
            let camera = runtime.update(
                input.take_camera_input(),
                use_requested,
                elapsed,
            );
            renderer.set_camera(
                camera.position.to_array(),
                camera.forward.to_array(),
            )?;
            runtime.plane_heights(self.plane_heights.next());
            if let Some(heights) = self.plane_heights.changed_nonempty() {
                renderer.set_plane_heights(heights)?;
                if let Some(automap) = &mut self.automap {
                    automap.mark_dirty();
                }
            }
            if let (Some(automap), Some((level, body))) =
                (&mut self.automap, runtime.player())
            {
                automap.update(
                    level,
                    body,
                    window_size,
                    f64::from(elapsed),
                    renderer,
                    self.screen_sprites.next(),
                )?;
            }
            if let Some(scene) = &self.scene {
                scene.batch_materials(
                    runtime.level_seconds(),
                    |line| runtime.switch_toggled(line),
                    self.batch_materials.next(),
                );
                if let Some(materials) = self.batch_materials.changed() {
                    renderer.set_batch_materials(materials)?;
                }
            }
            runtime.sector_lights(self.sector_lights.next());
            if let Some(lights) = self.sector_lights.changed_nonempty() {
                renderer.set_sector_lights(lights)?;
            }
        }

        if let Some(sprites) = self.screen_sprites.changed() {
            renderer.set_screen_sprites(sprites)?;
        }
        Ok(())
    }
}
