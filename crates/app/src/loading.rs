//! Virtual-screen loading layout and its renderer-neutral artwork types.

use redlink_render::{Renderer, ScreenImage};

use crate::AppError;
use crate::screen::{ScreenFont, ScreenPicture};
use crate::ui::{ScreenAnimationPhase, ScreenUi, ScreenUiBuilder};

pub(crate) mod doom;

const WIDTH: usize = 320;
const HEIGHT: usize = 200;

pub(crate) struct LoadingComposition {
    palette: Vec<u8>,
    background: LoadingBackground,
    font: Vec<LoadingGlyph>,
    elements: Vec<LoadingElement>,
}

#[derive(Clone)]
pub(crate) struct LoadingImage {
    width: u32,
    height: u32,
    texels: Vec<u8>,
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
    Picture { image: LoadingImage, position: [f32; 2] },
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
    from: [f32; 2],
    to: [f32; 2],
}

struct LoadingText {
    value: String,
    center: [f32; 2],
}

pub(crate) struct LoadingScreen {
    ui: ScreenUi,
}

impl LoadingScreen {
    pub(crate) fn new(renderer: &mut Renderer<'_>) -> Result<Self, AppError> {
        let background = solid_background(0);
        let images = [ScreenImage {
            width: WIDTH as u32,
            height: HEIGHT as u32,
            texels: &background,
        }];
        renderer.set_screen_images(&images, &placeholder_palette())?;
        let mut builder = ScreenUiBuilder::new(ScreenFont::from_glyphs([]));
        builder.picture(
            ScreenPicture {
                image: 0,
                width: WIDTH as u16,
                height: HEIGHT as u16,
                offset: [0, 0],
            },
            [0.0, 0.0],
        );
        Ok(Self { ui: builder.build() })
    }

    pub(crate) fn set_composition(
        &mut self,
        renderer: &mut Renderer<'_>,
        composition: LoadingComposition,
    ) -> Result<(), AppError> {
        let background = match composition.background {
            LoadingBackground::Solid(color) => solid_background(color),
            LoadingBackground::Tiled(flat) => tile_background(&flat),
        };
        let mut images = Vec::new();
        let background_picture = push_image(
            &mut images,
            LoadingImage {
                width: WIDTH as u32,
                height: HEIGHT as u32,
                texels: background,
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
                    let picture = push_image(&mut images, image);
                    builder.picture(picture, position);
                }
                LoadingElement::Animation(animation) => {
                    let phases = animation
                        .phases
                        .into_iter()
                        .map(|phase| ScreenAnimationPhase {
                            frames: phase
                                .frames
                                .into_iter()
                                .map(|image| push_image(&mut images, image))
                                .collect(),
                            frame_seconds: phase.frame_seconds,
                            duration: phase.duration,
                            from: phase.from,
                            to: phase.to,
                        })
                        .collect();
                    builder.animation(phases);
                }
                LoadingElement::Text(text) => {
                    builder.centered_text(&text.value, text.center);
                }
            }
        }
        let ui = builder.build();
        let screen_images: Vec<_> = images
            .iter()
            .map(|image| ScreenImage {
                width: image.width,
                height: image.height,
                texels: &image.texels,
            })
            .collect();
        renderer.set_screen_images(&screen_images, &composition.palette)?;
        self.ui = ui;
        Ok(())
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

fn solid_background(color: u8) -> Vec<u8> {
    (0..WIDTH * HEIGHT).flat_map(|_| [color, 255]).collect()
}

fn tile_background(flat: &LoadingImage) -> Vec<u8> {
    let width = flat.width as usize;
    let height = flat.height as usize;
    let Some(expected_len) =
        width.checked_mul(height).and_then(|pixels| pixels.checked_mul(2))
    else {
        return solid_background(0);
    };
    if width == 0 || height == 0 || flat.texels.len() != expected_len {
        return solid_background(0);
    }

    let mut image = vec![0; WIDTH * HEIGHT * 2];
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let source = ((y % height) * width + x % width) * 2;
            let target = (y * WIDTH + x) * 2;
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

fn placeholder_palette() -> Vec<u8> {
    let mut palette = vec![0; 256 * 4];
    for entry in palette.chunks_exact_mut(4) {
        entry[3] = 255;
    }
    palette
}
