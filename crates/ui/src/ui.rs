//! Reusable viewport-screen elements shared by menus, overlays and loading UI.

use web_time::Instant;

use redlink_render::{ScreenShade, ScreenSprite};

use crate::screen::{FittedText, ScreenFont, ScreenPicture};

/// A live viewport-space composition using one bitmap font.
#[derive(Clone, Debug)]
pub struct ScreenUi {
    font: ScreenFont,
    elements: Vec<Option<UiElement>>,
    started: Instant,
    scale: [f32; 2],
    framed: bool,
}

/// Stable handle for one UI element until it is removed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScreenUiId(usize);

#[derive(Clone, Debug)]
enum UiElement {
    Text(TextElement),
    Picture {
        picture: ScreenPicture,
        position: [f32; 2],
        visible: bool,
        mirrored: bool,
        shade: ScreenShade,
    },
    Animation(ScreenAnimation),
}

#[derive(Clone, Debug)]
struct TextElement {
    text: String,
    position: [f32; 2],
    alignment: TextAlignment,
    /// What the font is scaled by.
    size: f32,
    shade: ScreenShade,
    visible: bool,
    dirty: bool,
    sprites: Vec<ScreenSprite>,
}

impl TextElement {
    fn lay_out(&mut self, font: &ScreenFont) {
        let mut position = self.position;
        let width = font.measure_width(&self.text) * self.size;
        position[0] -= match self.alignment {
            TextAlignment::Left => 0.0,
            TextAlignment::Center => width * 0.5,
            TextAlignment::Right => width,
        };
        self.sprites = font.layout_scaled(&self.text, position, self.size);
        self.dirty = false;
    }
}

#[derive(Clone, Copy, Debug)]
enum TextAlignment {
    Left,
    Center,
    Right,
}

/// One timed phase in an image animation.
#[derive(Clone, Debug)]
pub struct ScreenAnimationPhase {
    pub frames: Vec<ScreenPicture>,
    pub frame_seconds: f32,
    pub duration: f32,
    pub from: [f32; 2],
    pub to: [f32; 2],
}

#[derive(Clone, Debug)]
struct ScreenAnimation {
    phases: Vec<ScreenAnimationPhase>,
    visible: bool,
}

/// Incremental builder for visible, conditional, and animated screen content.
pub struct ScreenUiBuilder {
    ui: ScreenUi,
}

impl ScreenUiBuilder {
    pub fn new(font: ScreenFont) -> Self {
        Self {
            ui: ScreenUi {
                font,
                elements: Vec::new(),
                started: Instant::now(),
                scale: [1.0, 1.0],
                framed: false,
            },
        }
    }

    /// Adds left-aligned text at its top-left viewport-space position.
    pub fn text(&mut self, text: &str, position: [f32; 2]) -> ScreenUiId {
        self.ui.add_aligned(text, position, TextAlignment::Left)
    }

    pub fn centered_text(
        &mut self,
        text: &str,
        center: [f32; 2],
    ) -> ScreenUiId {
        self.ui.add_centered(text, center)
    }

    /// Adds the lines of a fitted text, each centred and `row` below the one
    /// before at full size, and returns where the next line would be.
    pub fn centered_lines(
        &mut self,
        text: &FittedText,
        [center, top]: [f32; 2],
        row: f32,
    ) -> f32 {
        let mut y = top;
        for line in &text.lines {
            let id = self.centered_text(line, [center, y]);
            self.ui.set_text_size(id, text.size);
            y += row * text.size;
        }
        y
    }

    /// As [`Self::centered_lines`], with every line starting at the left.
    pub fn text_lines(
        &mut self,
        text: &FittedText,
        [left, top]: [f32; 2],
        row: f32,
    ) {
        for (index, line) in text.lines.iter().enumerate() {
            let y = top + index as f32 * row * text.size;
            let id = self.text(line, [left, y]);
            self.ui.set_text_size(id, text.size);
        }
    }

    pub fn right_aligned_text(
        &mut self,
        text: &str,
        right: [f32; 2],
    ) -> ScreenUiId {
        let id = self.text(text, right);
        if let Some(Some(UiElement::Text(element))) =
            self.ui.elements.get_mut(id.0)
        {
            element.alignment = TextAlignment::Right;
        }
        id
    }

    /// Places a picture by its top-left viewport-space position.
    pub fn picture(
        &mut self,
        picture: ScreenPicture,
        position: [f32; 2],
    ) -> ScreenUiId {
        self.ui.push_element(UiElement::Picture {
            picture,
            position,
            visible: true,
            mirrored: false,
            shade: ScreenShade::Plain,
        })
    }

    /// Places a picture drawn mirrored within the same box.
    pub fn mirrored_picture(
        &mut self,
        picture: ScreenPicture,
        position: [f32; 2],
    ) -> ScreenUiId {
        self.ui.push_element(UiElement::Picture {
            picture,
            position,
            visible: true,
            mirrored: true,
            shade: ScreenShade::Plain,
        })
    }

    /// Colors a picture otherwise than plain.
    pub fn shade_picture(&mut self, id: ScreenUiId, color: ScreenShade) {
        if let Some(Some(UiElement::Picture { shade, .. })) =
            self.ui.elements.get_mut(id.0)
        {
            *shade = color;
        }
    }

    pub fn animation(
        &mut self,
        phases: Vec<ScreenAnimationPhase>,
    ) -> ScreenUiId {
        self.ui.push_element(UiElement::Animation(ScreenAnimation {
            phases,
            visible: true,
        }))
    }

    /// Clips everything to the centred page frame; see
    /// [`ScreenSprite::framed`].
    pub fn framed(&mut self) {
        self.ui.framed = true;
    }

    pub fn build(self) -> ScreenUi {
        self.ui
    }
}

impl ScreenUi {
    pub fn new(font: ScreenFont) -> Self {
        ScreenUiBuilder::new(font).build()
    }

    pub fn set_scale(&mut self, scale: [f32; 2]) {
        self.scale = scale;
    }

    pub fn add(&mut self, text: &str, position: [f32; 2]) -> ScreenUiId {
        self.add_aligned(text, position, TextAlignment::Left)
    }

    pub fn add_right_aligned(
        &mut self,
        text: &str,
        position: [f32; 2],
    ) -> ScreenUiId {
        self.add_aligned(text, position, TextAlignment::Right)
    }

    pub fn add_centered(&mut self, text: &str, center: [f32; 2]) -> ScreenUiId {
        self.add_aligned(text, center, TextAlignment::Center)
    }

    fn add_aligned(
        &mut self,
        text: &str,
        position: [f32; 2],
        alignment: TextAlignment,
    ) -> ScreenUiId {
        self.push_element(UiElement::Text(TextElement {
            text: text.to_owned(),
            position,
            alignment,
            size: 1.0,
            shade: ScreenShade::Plain,
            visible: true,
            dirty: true,
            sprites: Vec::new(),
        }))
    }

    fn push_element(&mut self, element: UiElement) -> ScreenUiId {
        let id = ScreenUiId(self.elements.len());
        self.elements.push(Some(element));
        id
    }

    pub fn set_text(&mut self, id: ScreenUiId, text: &str) -> bool {
        let Some(Some(UiElement::Text(element))) = self.elements.get_mut(id.0)
        else {
            return false;
        };
        if element.text != text {
            element.text.clear();
            element.text.push_str(text);
            element.dirty = true;
        }
        true
    }

    pub fn set_position(&mut self, id: ScreenUiId, position: [f32; 2]) -> bool {
        let Some(Some(UiElement::Text(element))) = self.elements.get_mut(id.0)
        else {
            return false;
        };
        if element.position != position {
            element.position = position;
            element.dirty = true;
        }
        true
    }

    pub fn set_text_shade(&mut self, id: ScreenUiId, shade: ScreenShade) {
        if let Some(Some(UiElement::Text(element))) =
            self.elements.get_mut(id.0)
        {
            element.shade = shade;
        }
    }

    fn set_text_size(&mut self, id: ScreenUiId, size: f32) {
        if let Some(Some(UiElement::Text(element))) =
            self.elements.get_mut(id.0)
        {
            element.size = size;
            element.dirty = true;
        }
    }

    pub fn set_visible(&mut self, id: ScreenUiId, visible: bool) -> bool {
        let Some(Some(element)) = self.elements.get_mut(id.0) else {
            return false;
        };
        match element {
            UiElement::Text(element) => element.visible = visible,
            UiElement::Picture { visible: state, .. }
            | UiElement::Animation(ScreenAnimation {
                visible: state, ..
            }) => {
                *state = visible;
            }
        }
        true
    }

    pub fn remove(&mut self, id: ScreenUiId) -> bool {
        let Some(element) = self.elements.get_mut(id.0) else {
            return false;
        };
        element.take().is_some()
    }

    pub fn append_sprites(&mut self, output: &mut Vec<ScreenSprite>) {
        let first = output.len();
        self.append_elements(output);
        if self.framed {
            for sprite in output.get_mut(first..).into_iter().flatten() {
                sprite.framed = true;
            }
        }
    }

    fn append_elements(&mut self, output: &mut Vec<ScreenSprite>) {
        let elapsed = self.started.elapsed().as_secs_f32();
        for element in self.elements.iter_mut().flatten() {
            match element {
                UiElement::Text(text) => {
                    if !text.visible {
                        continue;
                    }
                    if text.dirty {
                        text.lay_out(&self.font);
                    }
                    output.extend(text.sprites.iter().copied().map(
                        |mut sprite| {
                            sprite.shade = text.shade;
                            sprite.position[0] *= self.scale[0];
                            sprite.position[1] *= self.scale[1];
                            sprite.scale[0] *= self.scale[0];
                            sprite.scale[1] *= self.scale[1];
                            sprite
                        },
                    ));
                }
                UiElement::Picture {
                    picture,
                    position,
                    visible,
                    mirrored,
                    shade,
                } => {
                    if *visible {
                        let width = if *mirrored {
                            f32::from(picture.width)
                        } else {
                            0.0
                        };
                        let direction = if *mirrored { -1.0 } else { 1.0 };
                        output.push(ScreenSprite {
                            image: picture.image,
                            position: [
                                (position[0] + width) * self.scale[0],
                                position[1] * self.scale[1],
                            ],
                            scale: [direction * self.scale[0], self.scale[1]],
                            shade: *shade,
                            framed: false,
                            part: None,
                        });
                    }
                }
                UiElement::Animation(animation) => {
                    if animation.visible {
                        append_animation(
                            animation, elapsed, self.scale, output,
                        );
                    }
                }
            }
        }
    }
}

fn append_animation(
    animation: &ScreenAnimation,
    elapsed: f32,
    scale: [f32; 2],
    output: &mut Vec<ScreenSprite>,
) {
    let cycle_duration: f32 =
        animation.phases.iter().map(|phase| phase.duration).sum();
    if cycle_duration <= 0.0 {
        return;
    }
    let mut time = elapsed % cycle_duration;
    for phase in &animation.phases {
        if time >= phase.duration {
            time -= phase.duration;
            continue;
        }
        if phase.frames.is_empty() || phase.frame_seconds <= 0.0 {
            return;
        }
        let frame =
            (time / phase.frame_seconds).floor() as usize % phase.frames.len();
        let progress = (time / phase.duration).clamp(0.0, 1.0);
        let Some(picture) = phase.frames.get(frame).copied() else {
            return;
        };
        output.push(ScreenSprite {
            image: picture.image,
            position: [
                (phase.from[0] + (phase.to[0] - phase.from[0]) * progress)
                    * scale[0],
                (phase.from[1] + (phase.to[1] - phase.from[1]) * progress)
                    * scale[1],
            ],
            scale,
            shade: ScreenShade::Plain,
            framed: false,
            part: None,
        });
        return;
    }
}
