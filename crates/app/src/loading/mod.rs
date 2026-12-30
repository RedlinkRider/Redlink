//! Full-viewport loading layout and its renderer-neutral artwork types.

use redlink_render::{RenderError, Renderer, ScreenImage, screen_space_size};
use tracing::warn;

use crate::AppError;
use crate::screen::{ScreenFont, ScreenPicture};
use crate::ui::{
    ScreenAnchor, ScreenAnimationPhase, ScreenUi, ScreenUiBuilder, ScreenUiId,
};

pub(crate) mod doom;

const HEIGHT: u32 = 200;

pub(crate) struct LoadingComposition {
    palette: Vec<u8>,
    background: LoadingBackground,
    font: Vec<LoadingGlyph>,
    elements: Vec<LoadingElement>,
    status_y: Option<f32>,
}

#[derive(Clone)]
pub(crate) struct LoadingImage {
    width: u32,
    height: u32,
    texels: Vec<u8>,
    colors: Option<Vec<[u8; 4]>>,
    offset: [i16; 2],
}

pub(crate) struct LoadingGlyph {
    character: char,
    image: LoadingImage,
}

enum LoadingBackground {
    Solid(u8),
    Tiled(LoadingImage),
}

enum LoadingElement {
    Picture { image: LoadingImage, position: LoadingPosition },
    Animation(LoadingAnimation),
    Text(LoadingText),
}

struct LoadingAnimation {
    phases: Vec<AnimationPhase>,
}

struct AnimationPhase {
    frames: Vec<LoadingImage>,
    frame_seconds: f32,
    duration: f32,
    from: LoadingPosition,
    to: LoadingPosition,
}

#[derive(Clone, Copy)]
pub(crate) struct LoadingPosition {
    horizontal: ScreenAnchor,
    y: f32,
}

impl LoadingPosition {
    pub(crate) const fn left(inset: f32, y: f32) -> Self {
        Self { horizontal: ScreenAnchor::Left(inset), y }
    }

    pub(crate) const fn center(y: f32) -> Self {
        Self { horizontal: ScreenAnchor::Center(0.0), y }
    }

    pub(crate) const fn right(inset: f32, y: f32) -> Self {
        Self { horizontal: ScreenAnchor::Right(inset), y }
    }

    fn resolve(self, viewport_width: f32, content_width: f32) -> [f32; 2] {
        [self.horizontal.x(viewport_width, content_width), self.y]
    }
}

struct LoadingText {
    value: String,
    center: LoadingPosition,
}

pub(crate) struct LoadingScreen {
    ui: ScreenUi,
    composed: bool,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) pending: Option<LoadingComposition>,
    status: &'static str,
    status_id: Option<ScreenUiId>,
}

impl LoadingScreen {
    pub(crate) fn new() -> Self {
        Self {
            ui: ScreenUi::new(ScreenFont::from_glyphs([])),
            composed: false,
            #[cfg(not(target_arch = "wasm32"))]
            pending: None,
            status: "",
            status_id: None,
        }
    }

    /// Whether its artwork is shown; until then there is nothing to present.
    pub(crate) const fn composed(&self) -> bool {
        self.composed
    }

    /// The worker can report a stage before it sends the artwork.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn set_status(&mut self, status: &'static str) -> bool {
        if self.status == status {
            return false;
        }
        self.status = status;
        self.status_id.is_some_and(|id| self.ui.set_text(id, status))
    }

    /// Shows `composition`, and returns whether the GPU could hold it.
    pub(crate) fn set_composition(
        &mut self,
        renderer: &mut Renderer<'_>,
        composition: LoadingComposition,
    ) -> Result<bool, AppError> {
        let viewport_width = viewport_width(renderer);
        let background = match composition.background {
            LoadingBackground::Solid(color) => {
                solid_background(viewport_width, HEIGHT, color)
            }
            LoadingBackground::Tiled(flat) => {
                tile_background(&flat, viewport_width, HEIGHT)
            }
        };
        let mut images = Vec::new();
        let background_picture = push_image(
            &mut images,
            LoadingImage {
                width: viewport_width,
                height: HEIGHT,
                texels: background,
                colors: None,
                offset: [0, 0],
            },
        );
        let mut glyphs = Vec::with_capacity(composition.font.len());
        for glyph in composition.font {
            let picture = push_image(&mut images, glyph.image);
            glyphs.push((glyph.character, picture));
        }
        let font = ScreenFont::from_glyphs(glyphs);
        let mut builder = ScreenUiBuilder::new(font);
        builder.picture(background_picture, [0.0, 0.0]);
        for element in composition.elements {
            match element {
                LoadingElement::Picture { image, position } => {
                    let position = position
                        .resolve(viewport_width as f32, image.width as f32);
                    let picture = push_image(&mut images, image);
                    builder.picture(picture, position);
                }
                LoadingElement::Animation(animation) => {
                    let phases = animation
                        .phases
                        .into_iter()
                        .map(|phase| {
                            let max_width = phase
                                .frames
                                .iter()
                                .map(|image| image.width as f32)
                                .fold(0.0, f32::max);
                            let from = phase
                                .from
                                .resolve(viewport_width as f32, max_width);
                            let to = phase
                                .to
                                .resolve(viewport_width as f32, max_width);
                            let frames = phase
                                .frames
                                .into_iter()
                                .map(|image| push_image(&mut images, image))
                                .collect();
                            ScreenAnimationPhase {
                                frames,
                                frame_seconds: phase.frame_seconds,
                                duration: phase.duration,
                                from,
                                to,
                            }
                        })
                        .collect();
                    builder.animation(phases);
                }
                LoadingElement::Text(text) => {
                    builder.centered_text(
                        &text.value,
                        text.center.resolve(viewport_width as f32, 0.0),
                    );
                }
            }
        }
        let status_id = composition.status_y.map(|y| {
            builder.centered_text(self.status, [viewport_width as f32 * 0.5, y])
        });
        let ui = builder.build();
        let screen_images: Vec<_> = images
            .iter()
            .map(|image| ScreenImage {
                width: image.width,
                height: image.height,
                texels: &image.texels,
                colors: image.colors.as_deref(),
                drawn_size: None,
            })
            .collect();
        if let Err(error) =
            renderer.set_screen_images(&screen_images, &composition.palette)
        {
            if matches!(error, RenderError::ScreenAtlasTooLarge) {
                warn!(
                    "loading artwork exceeds the GPU texture limit; keeping the placeholder screen"
                );
                return Ok(false);
            }
            return Err(error.into());
        }
        self.ui = ui;
        self.status_id = status_id;
        self.composed = true;
        Ok(true)
    }

    pub(crate) fn draw(
        &mut self,
        renderer: &mut Renderer<'_>,
    ) -> Result<(), AppError> {
        let mut sprites = Vec::new();
        self.ui.append_sprites(&mut sprites);
        renderer.set_screen_sprites(&sprites)?;
        Ok(())
    }
}

fn viewport_width(renderer: &Renderer<'_>) -> u32 {
    let size = renderer.surface_size();
    screen_space_size(size.width, size.height)[0].ceil().max(1.0) as u32
}

fn push_image(
    images: &mut Vec<LoadingImage>,
    image: LoadingImage,
) -> ScreenPicture {
    let index = images.len() as u32;
    let picture = ScreenPicture {
        image: index,
        width: image.width as u16,
        height: image.height as u16,
        offset: image.offset,
    };
    images.push(image);
    picture
}

fn solid_background(width: u32, height: u32, color: u8) -> Vec<u8> {
    (0..width as usize * height as usize).flat_map(|_| [color, 255]).collect()
}

/// Tiles `flat` in page units from the corner of the centred 320-wide page.
fn tile_background(flat: &LoadingImage, width: u32, height: u32) -> Vec<u8> {
    let width = width as usize;
    let height = height as usize;
    let source_width = flat.width as usize;
    let source_height = flat.height as usize;
    let Some(expected_len) = source_width
        .checked_mul(source_height)
        .and_then(|pixels| pixels.checked_mul(2))
    else {
        return solid_background(width as u32, height as u32, 0);
    };
    if source_width == 0
        || source_height == 0
        || flat.texels.len() != expected_len
    {
        return solid_background(width as u32, height as u32, 0);
    }

    let page_left = (width as isize - 320) / 2;
    let mut image = vec![0; width * height * 2];
    for y in 0..height {
        for x in 0..width {
            let column = (x as isize - page_left)
                .rem_euclid(source_width as isize)
                as usize;
            let source = ((y % source_height) * source_width + column) * 2;
            let target = (y * width + x) * 2;
            if let (Some(source), Some(target)) = (
                flat.texels.get(source..source + 2),
                image.get_mut(target..target + 2),
            ) {
                target.copy_from_slice(source);
            }
        }
    }
    image
}

#[cfg(test)]
mod tests {
    use super::{LoadingImage, tile_background};

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn loading_stages_arrive_before_the_art_and_refresh_only_on_change() {
        let mut screen = super::LoadingScreen::new();
        assert!(!screen.set_status("Selecting map"));
        assert_eq!(screen.status, "Selecting map");
        screen.status_id =
            Some(screen.ui.add_centered(screen.status, [160.0, 100.0]));
        assert!(!screen.set_status("Selecting map"));
        assert!(screen.set_status("Building map scene"));
        assert!(!screen.set_status("Building map scene"));
    }

    #[test]
    fn a_tiled_background_starts_its_tiles_at_the_page_corner() {
        let flat = LoadingImage {
            width: 4,
            height: 1,
            texels: vec![10, 255, 11, 255, 12, 255, 13, 255],
            colors: None,
            offset: [0, 0],
        };
        let image = tile_background(&flat, 330, 1);
        let column = |x: usize| image.get(x * 2).copied();
        assert_eq!(column(5), Some(10));
        assert_eq!(column(6), Some(11));
        assert_eq!(column(4), Some(13));
    }
}
