//! Where the parts of a status bar lie.

use redlink_render::{ScreenShade, ScreenSprite};
use redlink_resources::{
    LumpName, StatusBarAlign, StatusBarAlignment, StatusBarElement,
    StatusBarElementKind, WideSide,
};

use super::fonts::{Cell, Glyph};
use super::{CLASSIC_WIDTH, StatusBarScene};
use crate::ScreenPicture;

/// What lies behind the face of the first player.
pub(super) const FACE_BACKGROUND: &str = "STFB0";

/// The room that something takes on the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Extent {
    pub from: [f32; 2],
    pub to: [f32; 2],
}

impl Extent {
    const fn new([x, y]: [f32; 2], [width, height]: [f32; 2]) -> Self {
        Self { from: [x, y], to: [x + width, y + height] }
    }

    fn moved(self, by: [f32; 2]) -> Self {
        Self { from: add(self.from, by), to: add(self.to, by) }
    }

    fn with(self, other: Option<Self>) -> Self {
        let Some(other) = other else { return self };
        let pick = |a: [f32; 2], b: [f32; 2], of: fn(f32, f32) -> f32| {
            [of(a[0], b[0]), of(a[1], b[1])]
        };
        Self {
            from: pick(self.from, other.from, f32::min),
            to: pick(self.to, other.to, f32::max),
        }
    }

    /// The room of both, or of the one there is.
    fn of_both(one: Option<Self>, other: Option<Self>) -> Option<Self> {
        one.map_or(other, |one| Some(one.with(other)))
    }
}

fn add(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0] + b[0], a[1] + b[1]]
}

/// How far something of `size` moves back to lie with its middle or end where
/// its start was. Halves are cut to whole units, as Doom's places are whole.
fn back(align: StatusBarAlign, size: f32) -> f32 {
    match align {
        StatusBarAlign::Start => 0.0,
        StatusBarAlign::Middle => (size * 0.5).trunc(),
        StatusBarAlign::End => size,
    }
}

/// How something is drawn.
#[derive(Clone, Copy)]
struct Look {
    alignment: StatusBarAlignment,
    /// The table that gives it other colors.
    colors: Option<LumpName>,
}

/// Puts the pictures of a status bar on a page of 320 by 200 units.
pub(super) struct Painter<'a> {
    scene: &'a StatusBarScene<'a>,
    sprites: Vec<ScreenSprite>,
}

impl<'a> Painter<'a> {
    pub(super) const fn new(scene: &'a StatusBarScene<'a>) -> Self {
        Self { scene, sprites: Vec::new() }
    }

    /// The pictures of a bar that starts at the row `top`.
    pub(super) fn paint(
        mut self,
        elements: &[StatusBarElement],
        top: f32,
    ) -> Vec<ScreenSprite> {
        let beside = (self.scene.screen_width - CLASSIC_WIDTH) * 0.5;
        self.elements(elements, [0.0, top], beside.max(0.0));
        self.sprites
    }

    /// Draws elements around the place of their parent. `beside` is how far
    /// those move that keep to the edge of a wide screen.
    fn elements(
        &mut self,
        elements: &[StatusBarElement],
        parent: [f32; 2],
        beside: f32,
    ) -> Option<Extent> {
        elements.iter().fold(None, |extent, element| {
            let own = self.element(element, element.alignment, parent, beside);
            Extent::of_both(extent, own)
        })
    }

    /// Draws an element with its children. Returns the room they take, as if
    /// the screen were not wide, or `None` if they do not show.
    fn element(
        &mut self,
        element: &StatusBarElement,
        alignment: StatusBarAlignment,
        parent: [f32; 2],
        beside: f32,
    ) -> Option<Extent> {
        let StatusBarScene { values, pictures, screen_width, .. } = *self.scene;
        if !values.allow(&element.conditions, screen_width, pictures) {
            return None;
        }
        let beside_by = match alignment.side {
            Some(WideSide::Left) => -beside,
            Some(WideSide::Right) => beside,
            None => 0.0,
        };
        let place = add(parent, element.position.map(|it| it as f32));
        let place = add(place, [beside_by, 0.0]);
        let extent = if element.kind == StatusBarElementKind::Canvas {
            self.canvas(&element.children, alignment, place, beside)
        } else {
            let look = Look { alignment, colors: element.translation };
            let own = self.own(&element.kind, look, place);
            // Only a canvas lets its children go to the edge of the screen.
            let children = self.elements(&element.children, place, 0.0);
            Extent::of_both(own, children)
        };
        extent.map(|it| it.moved([-beside_by, 0.0]))
    }

    /// Draws the children of a canvas, then moves them so that the asked part
    /// of the room they take lies at `place`.
    fn canvas(
        &mut self,
        children: &[StatusBarElement],
        alignment: StatusBarAlignment,
        place: [f32; 2],
        beside: f32,
    ) -> Option<Extent> {
        let first = self.sprites.len();
        let extent = self.elements(children, place, beside)?;
        let StatusBarAlignment { across, down, .. } = alignment;
        let by = |align, axis: fn([f32; 2]) -> f32| {
            let [place, from, to] = [place, extent.from, extent.to].map(axis);
            match align {
                StatusBarAlign::Start => 0.0,
                StatusBarAlign::Middle => {
                    -((from - place + to - place) * 0.5).trunc()
                }
                StatusBarAlign::End => place - to,
            }
        };
        let by = [by(across, |[x, _]| x), by(down, |[_, y]| y)];
        self.shift(first, by);
        Some(extent.moved(by))
    }

    /// Moves everything drawn since there were `first` pictures.
    fn shift(&mut self, first: usize, by: [f32; 2]) {
        for sprite in self.sprites.iter_mut().skip(first) {
            sprite.position = add(sprite.position, by);
        }
    }

    /// Draws an element without its children.
    fn own(
        &mut self,
        element: &StatusBarElementKind,
        look: Look,
        place: [f32; 2],
    ) -> Option<Extent> {
        use StatusBarElementKind as Kind;

        match element {
            Kind::Graphic { patch, .. } => self.picture(*patch, look, place),
            Kind::Face { .. } => {
                let name = self.scene.face.picture_name()?;
                self.picture(name, look, place)
            }
            Kind::FaceBackground { .. } => {
                let name = LumpName::parse(FACE_BACKGROUND).ok()?;
                self.picture(name, look, place)
            }
            Kind::Number { number, font, max_length, percent } => {
                let font = self.scene.art.number_fonts.get(*font)?;
                let number = self.scene.values.number(*number).unwrap_or(0);
                let glyphs = font.glyphs(number, *max_length, *percent);
                self.glyphs(&glyphs, font.cell, look, place)
            }
            _ => None,
        }
    }

    fn picture(
        &mut self,
        name: LumpName,
        look: Look,
        place: [f32; 2],
    ) -> Option<Extent> {
        let pictures = self.scene.pictures;
        let find = |name| pictures.get_in(name, look.colors);
        let picture = find(name).or_else(|| find(skull_of(name)?))?;
        let size = [picture.width, picture.height].map(f32::from);
        Some(self.put(picture, look, place, size))
    }

    /// Draws a picture that takes the room `size` at `place`.
    fn put(
        &mut self,
        picture: ScreenPicture,
        look: Look,
        place: [f32; 2],
        [width, height]: [f32; 2],
    ) -> Extent {
        let StatusBarAlignment { across, down, ignores_offsets, .. } =
            look.alignment;
        let [no_left, no_top] = ignores_offsets;
        let [left, top] = picture.offset.map(f32::from);
        // The middle is that of the picture, whatever its offset says.
        let offset = |align, none: bool, offset: f32| {
            if none || align == StatusBarAlign::Middle { 0.0 } else { offset }
        };
        let [x, y] = place;
        let position = [
            x - back(across, width) - offset(across, no_left, left),
            y - back(down, height) - offset(down, no_top, top),
        ];
        self.sprites.push(ScreenSprite {
            image: picture.image,
            position,
            scale: [1.0; 2],
            shade: ScreenShade::Plain,
            framed: false,
            part: None,
        });
        Extent::new(position, [width, height])
    }

    /// Draws a row of digits or letters.
    fn glyphs(
        &mut self,
        glyphs: &[Glyph],
        cell: Cell,
        look: Look,
        [x, y]: [f32; 2],
    ) -> Option<Extent> {
        let width = |glyph: &Glyph| {
            cell.width.unwrap_or_else(|| f32::from(glyph.picture.width))
        };
        let all = glyphs.iter().map(width).sum();
        let StatusBarAlignment { across, down, .. } = look.alignment;
        // The row as a whole is aligned, so each picture starts at its place.
        let mut one = look;
        one.alignment.across = StatusBarAlign::Start;
        one.alignment.ignores_offsets[0] |= across == StatusBarAlign::Middle;
        let start = x - back(across, all);
        let mut left = start;
        for glyph in glyphs {
            let size = [width(glyph), cell.height];
            let picture = self.scene.pictures.get_in(glyph.name, look.colors);
            let picture = picture.unwrap_or(glyph.picture);
            self.put(picture, one, [left, y], size);
            left += width(glyph);
        }
        let top = y - back(down, cell.height);
        (!glyphs.is_empty())
            .then(|| Extent::new([start, top], [all, cell.height]))
    }
}

/// The key of the same color that Doom has. A status bar can ask for a picture
/// of both keys, which only newer games bring.
fn skull_of(name: LumpName) -> Option<LumpName> {
    let skull = match name.as_str() {
        "STKEYS6" => "STKEYS3",
        "STKEYS7" => "STKEYS4",
        "STKEYS8" => "STKEYS5",
        _ => return None,
    };
    LumpName::parse(skull).ok()
}
