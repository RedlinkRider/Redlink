//! Where the parts of a status bar lie.

use redlink_render::{ScreenShade, ScreenSprite};
use redlink_resources::{
    LumpName, MinimapBackground, StatusBarAlign, StatusBarAlignment,
    StatusBarCrop, StatusBarElement, StatusBarElementKind, StatusBarFrame,
    StatusBarText, StatusBarWidget, Translucency, WideSide,
};

use super::fonts::{Letter, TextFont};
use super::{
    CLASSIC_WIDTH, StatusBarCarousel, StatusBarMinimap, StatusBarPart,
    StatusBarScene,
};
use crate::ScreenPicture;

/// What lies behind the face of the first player.
pub(super) const FACE_BACKGROUND: &str = "STFB0";

/// The table for what is complete, and for labels.
pub(super) const GREEN: &str = "CRGREEN";
/// How many map units a small map of the usual scale shows from its left to
/// its right. Source: Woof's minimap.
const MINIMAP_UNITS: f32 = 1024.0;
/// How much darker the view is behind a small map that asks for it.
const MINIMAP_DARKNESS: f32 = 0.6;
/// How far two weapons are apart that pass by.
const ICON_WIDTH: f32 = 64.0;
/// The height of a weapon as the player holds it, which stands in for one that
/// has no other picture: about that of the others as they lie on the floor.
const HELD_HEIGHT: f32 = 24.0;
/// How many of them show on each side of the chosen one.
const ICONS_BESIDE: usize = 2;
/// The room between two parts of a widget on the same line.
const PART_GAP: f32 = 8.0;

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
    shade: ScreenShade,
}

/// The part of a picture that shows.
#[derive(Clone, Copy)]
struct Cut {
    /// The room it takes, also where the picture has nothing.
    size: [f32; 2],
    /// Where the picture starts in that room.
    inset: [f32; 2],
    /// Its left and top in the picture, its width and height.
    part: [u32; 4],
}

impl Cut {
    fn new(crop: StatusBarCrop, picture: ScreenPicture) -> Self {
        let along = |from: i32, length: Option<u16>, all: u16| {
            let middle = if crop.centered { i32::from(all / 2) } else { 0 };
            let (from, all) = (from.saturating_add(middle), i32::from(all));
            let length = length.map_or((all - from).max(0), i32::from);
            let first = from.clamp(0, all);
            let last = from.saturating_add(length).clamp(0, all);
            let size = length as f32;
            let inset = (first - from.min(first)) as f32;
            let [first, shown] = [first, last - first].map(i32::cast_unsigned);
            (size, inset, first, shown)
        };
        let [left, top] = crop.from;
        let across = along(left, crop.width, picture.width);
        let down = along(top, crop.height, picture.height);
        Self {
            size: [across.0, down.0],
            inset: [across.1, down.1],
            part: [across.2, down.2, across.3, down.3],
        }
    }

    fn is_empty(self) -> bool {
        let [_, _, width, height] = self.part;
        width == 0 || height == 0
    }
}

/// Puts the pictures of a status bar on a page of 320 by 200 units.
pub(super) struct Painter<'a> {
    scene: &'a StatusBarScene<'a>,
    sprites: Vec<ScreenSprite>,
    minimap: Option<StatusBarMinimap>,
}

impl<'a> Painter<'a> {
    pub(super) const fn new(scene: &'a StatusBarScene<'a>) -> Self {
        Self { scene, sprites: Vec::new(), minimap: None }
    }

    /// The pictures of a bar that starts at the row `top`, and its small map.
    pub(super) fn paint(
        mut self,
        elements: &[StatusBarElement],
        top: f32,
    ) -> (Vec<ScreenSprite>, Option<StatusBarMinimap>) {
        let beside = (self.scene.screen_width - CLASSIC_WIDTH) * 0.5;
        self.elements(elements, [0.0, top], beside.max(0.0));
        (self.sprites, self.minimap)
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
        let children = &element.children;
        let extent = match element.kind {
            StatusBarElementKind::Canvas => {
                self.canvas(children, alignment, place, beside)
            }
            StatusBarElementKind::List { horizontal, spacing } => {
                let axis = usize::from(!horizontal);
                self.list(children, alignment, axis, spacing as f32, place)
            }
            _ => {
                let look = Look {
                    alignment,
                    colors: element.translation,
                    shade: self.shade(element),
                };
                let own = self.own(&element.kind, look, place);
                // Only a canvas lets its children go to the screen's edge.
                let children = self.elements(children, place, 0.0);
                Extent::of_both(own, children)
            }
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

    /// Draws the children of a list one after the other, along the first
    /// `axis` if they stand side by side, or else along the second. Along it,
    /// `alignment` counts for the whole list, and across it for each child.
    /// Their own does not count, and those that show nothing take no room.
    fn list(
        &mut self,
        children: &[StatusBarElement],
        alignment: StatusBarAlignment,
        axis: usize,
        spacing: f32,
        place: [f32; 2],
    ) -> Option<Extent> {
        let mut shown = Vec::new();
        for child in children {
            let first = self.sprites.len();
            let mut own = child.alignment;
            own.across = StatusBarAlign::Start;
            own.down = StatusBarAlign::Start;
            own.side = None;
            if let Some(extent) = self.element(child, own, [0.0; 2], 0.0) {
                let [x, y] = child.position.map(|it| it as f32);
                let size = add(extent.to, [-x, -y]);
                shown.push((first, self.sprites.len(), extent, size));
            }
        }
        let along = |[x, y]: [f32; 2]| if axis == 0 { x } else { y };
        let lengths = shown.iter().map(|(.., size)| along(*size));
        let lengths = lengths.filter(|it| *it > 0.0);
        let gaps = lengths.clone().count().saturating_sub(1) as f32;
        let whole = lengths.sum::<f32>() + gaps * spacing;
        let StatusBarAlignment { across, down, .. } = alignment;
        let mut next = 0.0;
        let mut all = None;
        for (first, end, extent, size) in shown {
            let [width, height] = size;
            let by = if axis == 0 {
                [next - back(across, whole), -back(down, height)]
            } else {
                [-back(across, width), next - back(down, whole)]
            };
            let by = add(place, by);
            for sprite in self.sprites.iter_mut().take(end).skip(first) {
                sprite.position = add(sprite.position, by);
            }
            all = Extent::of_both(all, Some(extent.moved(by)));
            if along(size) > 0.0 {
                next += along(size) + spacing;
            }
        }
        all
    }

    /// Moves everything drawn since there were `first` pictures.
    fn shift(&mut self, first: usize, by: [f32; 2]) {
        for sprite in self.sprites.iter_mut().skip(first) {
            sprite.position = add(sprite.position, by);
        }
    }

    /// Whether an element lets through what lies behind it.
    fn shade(&self, element: &StatusBarElement) -> ScreenShade {
        let art = self.scene.art;
        let own = element.transparency.and_then(|it| art.mixing.get(&it));
        own.or_else(|| {
            art.usual_mixing.as_ref().filter(|_| element.translucent)
        })
        .map_or(ScreenShade::Plain, |&it| ScreenShade::PlainTranslucent(it))
    }

    /// Draws an element without its children.
    fn own(
        &mut self,
        element: &StatusBarElementKind,
        mut look: Look,
        place: [f32; 2],
    ) -> Option<Extent> {
        use StatusBarElementKind as Kind;

        match element {
            Kind::Graphic { patch, crop } => {
                self.picture(*patch, look, *crop, place)
            }
            Kind::Face { crop } => {
                let name = self.scene.face.picture_name()?;
                self.picture(name, look, *crop, place)
            }
            Kind::FaceBackground { crop } => {
                let name = LumpName::parse(FACE_BACKGROUND).ok()?;
                self.picture(name, look, *crop, place)
            }
            Kind::Number { number, font, max_length, percent } => {
                let font = self.scene.art.number_fonts.get(*font)?;
                let number = self.scene.values.number(*number).unwrap_or(0);
                let glyphs = font.glyphs(number, *max_length, *percent);
                let letters = glyphs.into_iter();
                let row = letters.map(|it| font.cell.letter(Some(it)));
                self.row(
                    &row.collect::<Vec<_>>(),
                    font.cell.height,
                    look,
                    place,
                )
            }
            Kind::Animation { frames } => {
                let name = frame(frames, self.scene.level_tics)?;
                self.picture(name, look, None, place)
            }
            Kind::Text { text, font } => {
                let font = self.scene.art.text_fonts.get(*font)?;
                let titles = self.scene.titles;
                let line = font.line(
                    match text {
                        StatusBarText::Fixed(text) => text,
                        StatusBarText::MapTitle => &titles.title,
                        StatusBarText::MapLabel => &titles.label,
                        StatusBarText::MapAuthor => &titles.author,
                    },
                    None,
                );
                self.row(&line, font.cell.height, look, place)
            }
            Kind::Widget { widget, font, vertical, tics } => {
                let font = self.scene.art.text_fonts.get(*font)?;
                if *widget == StatusBarWidget::AnnounceLevelTitle {
                    let line = font.line(&self.scene.titles.title, None);
                    let share = announced(self.scene.level_tics, *tics)?;
                    look.shade = faded(look.shade, share);
                    return self.row(&line, font.cell.height, look, place);
                }
                let mut widgets = self.scene.widgets.iter();
                let (_, parts) = widgets.find(|(it, _)| it == widget)?;
                let vertical = *vertical
                    || matches!(
                        widget,
                        StatusBarWidget::CommandHistory
                            | StatusBarWidget::RenderStats
                    );
                let lines = widget_lines(parts, font, vertical);
                self.rows(&lines, font.cell.height, look, place)
            }
            Kind::Carousel => self.carousel(look, place),
            Kind::Minimap { size, background, scale } => {
                let minimap = StatusBarMinimap {
                    units_across: scale * MINIMAP_UNITS,
                    darkness: match background {
                        MinimapBackground::None => 0.0,
                        MinimapBackground::Dark => MINIMAP_DARKNESS,
                        MinimapBackground::Black => 1.0,
                    },
                };
                self.minimap(minimap, size.map(f32::from), look, place)
            }
            Kind::Canvas | Kind::List { .. } => None,
        }
    }

    /// Leaves a rectangle for the map around the player, unless the whole map
    /// is open. Only the first one of a bar shows.
    fn minimap(
        &mut self,
        minimap: StatusBarMinimap,
        size: [f32; 2],
        look: Look,
        [x, y]: [f32; 2],
    ) -> Option<Extent> {
        let [width, height] = size;
        if self.scene.values.automap_open
            || self.minimap.is_some()
            || width <= 0.0
            || height <= 0.0
        {
            return None;
        }
        self.minimap = Some(minimap);
        let StatusBarAlignment { across, down, .. } = look.alignment;
        let position = [x - back(across, width), y - back(down, height)];
        self.sprites.push(ScreenSprite {
            image: 0,
            position,
            scale: size,
            shade: ScreenShade::SmallMap,
            framed: false,
            part: None,
        });
        Some(Extent::new(position, size))
    }

    /// Draws the weapons that pass by, the chosen one in the middle of the
    /// page wherever the element is.
    fn carousel(&mut self, look: Look, [_, y]: [f32; 2]) -> Option<Extent> {
        let StatusBarCarousel { weapons, chosen, away } = self.scene.carousel;
        let first = chosen.saturating_sub(ICONS_BESIDE);
        let near = weapons.iter().enumerate().skip(first);
        let mut extent = None;
        for (place, icon) in near.take_while(|it| it.0 <= chosen + ICONS_BESIDE)
        {
            let is_chosen = place == *chosen;
            let name = if is_chosen { icon.chosen } else { icon.usual };
            let places = place as f32 - *chosen as f32 + away;
            let x = CLASSIC_WIDTH * 0.5 + (places * ICON_WIDTH).round();
            let own = [name, icon.sprite]
                .into_iter()
                .flatten()
                .find_map(|name| self.picture(name, look, None, [x, y]));
            let own = own.or_else(|| self.held(icon.held?, look, [x, y]));
            extent = Extent::of_both(extent, own);
        }
        extent
    }

    /// Draws the picture of a weapon in the player's hands small enough for
    /// its place among those that pass by. Its offsets are for the view, so it
    /// stands on its place as things on the floor do.
    fn held(
        &mut self,
        name: LumpName,
        look: Look,
        place: [f32; 2],
    ) -> Option<Extent> {
        let picture = self.scene.pictures.get_in(name, look.colors)?;
        let size = [picture.width, picture.height].map(f32::from);
        let [width, height] = size;
        let scale = (ICON_WIDTH / width).min(HELD_HEIGHT / height).min(1.0);
        let size = size.map(|it| it * scale);
        let offset = [size[0] * 0.5, size[1]].map(|it| it.round() as i16);
        let small = ScreenPicture { offset, ..picture };
        let extent = self.put(small, look, place, size);
        if let Some(sprite) = self.sprites.last_mut() {
            sprite.scale = [scale; 2];
        }
        Some(extent)
    }

    /// Draws lines one below the other. The alignment counts for all of them
    /// from top to bottom, and for each one from left to right.
    fn rows(
        &mut self,
        lines: &[Vec<Letter>],
        height: f32,
        look: Look,
        [x, y]: [f32; 2],
    ) -> Option<Extent> {
        let down = look.alignment.down;
        let all = lines.len() as f32 * height;
        let mut top = y - back(down, all) + back(down, height);
        lines.iter().fold(None, |extent, line| {
            let own = self.row(line, height, look, [x, top]);
            top += height;
            Extent::of_both(extent, own)
        })
    }

    fn picture(
        &mut self,
        name: LumpName,
        look: Look,
        crop: Option<StatusBarCrop>,
        place: [f32; 2],
    ) -> Option<Extent> {
        let pictures = self.scene.pictures;
        let find = |name| pictures.get_in(name, look.colors);
        let picture = find(name).or_else(|| find(skull_of(name)?))?;
        let size = [picture.width, picture.height].map(f32::from);
        let cut = crop.map(|crop| Cut::new(crop, picture));
        let first = self.sprites.len();
        let size = cut.map_or(size, |cut| cut.size);
        let extent = self.put(picture, look, place, size);
        if let Some(cut) = cut {
            let sprites = self.sprites.iter_mut().skip(first);
            for sprite in sprites {
                sprite.position = add(sprite.position, cut.inset);
                sprite.part = Some(cut.part);
            }
            if cut.is_empty() {
                self.sprites.truncate(first);
            }
        }
        Some(extent)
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
            shade: look.shade,
            framed: false,
            part: None,
        });
        Extent::new(position, [width, height])
    }

    /// Draws a row of digits or letters.
    fn row(
        &mut self,
        letters: &[Letter],
        height: f32,
        look: Look,
        [x, y]: [f32; 2],
    ) -> Option<Extent> {
        let all = letters.iter().map(|it| it.width).sum();
        let StatusBarAlignment { across, down, .. } = look.alignment;
        // The row as a whole is aligned, so each picture starts at its place.
        let mut one = look;
        one.alignment.across = StatusBarAlign::Start;
        one.alignment.ignores_offsets[0] |= across == StatusBarAlign::Middle;
        let start = x - back(across, all);
        let mut left = start;
        for &Letter { glyph, width, colors } in letters {
            if let Some(glyph) = glyph {
                let pictures = self.scene.pictures;
                let picture =
                    pictures.get_in(glyph.name, colors.or(look.colors));
                let picture = picture.unwrap_or(glyph.picture);
                self.put(picture, one, [left, y], [width, height]);
            }
            left += width;
        }
        let top = y - back(down, height);
        (!letters.is_empty()).then(|| Extent::new([start, top], [all, height]))
    }
}

/// The lines of a widget: one for all its parts, or one for each.
fn widget_lines(
    parts: &[StatusBarPart],
    font: &TextFont,
    vertical: bool,
) -> Vec<Vec<Letter>> {
    let green = LumpName::parse(GREEN).ok();
    let mut lines: Vec<Vec<Letter>> = Vec::new();
    for part in parts {
        let same_line = if vertical { None } else { lines.pop() };
        let mut line = match same_line {
            Some(mut line) => {
                line.push(Letter::gap(PART_GAP));
                line
            }
            None => Vec::new(),
        };
        let StatusBarPart { label, value, green_label, green_value } = part;
        line.extend(font.line(label, green.filter(|_| *green_label)));
        line.extend(font.line(value, green.filter(|_| *green_value)));
        lines.push(line);
    }
    lines
}

/// The seconds that the title of a map takes to come and to go at its start.
const ANNOUNCE_FADES: [f32; 2] = [0.25, 1.0];
/// How long it stays, if the lump does not say.
const ANNOUNCE_TICS: u32 = 88;
const TICS_PER_SECOND: f32 = 35.0;

/// How much of the title of a map shows after `tics` on it, from 0 to 1;
/// `None` when it is gone.
fn announced(tics: u32, lasts: Option<u32>) -> Option<f32> {
    let [appears, vanishes] = ANNOUNCE_FADES;
    let lasts = lasts.unwrap_or(ANNOUNCE_TICS);
    let gone = tics.saturating_sub(lasts) as f32 / TICS_PER_SECOND / vanishes;
    let come = tics as f32 / TICS_PER_SECOND / appears;
    (gone < 1.0).then(|| (1.0 - gone).min(come))
}

/// `shade` with only a `share` of the picture.
fn faded(shade: ScreenShade, share: f32) -> ScreenShade {
    let whole = Translucency { front: 1.0, back: 0.0 };
    let Translucency { front, back } = match shade {
        ScreenShade::PlainTranslucent(it) => it,
        _ if share < 1.0 => whole,
        shade => return shade,
    };
    ScreenShade::PlainTranslucent(Translucency {
        front: front * share,
        back: 1.0 - (1.0 - back) * share,
    })
}

/// The picture of an animation that shows after `tics`.
fn frame(frames: &[StatusBarFrame], tics: u32) -> Option<LumpName> {
    let whole = frames.iter().fold(0_u32, |sum, it| sum.wrapping_add(it.tics));
    let mut left = tics.checked_rem(whole)?;
    let shown = frames.iter().find(|frame| {
        let shows = left < frame.tics;
        left = left.saturating_sub(frame.tics);
        shows
    });
    shown.map(|frame| frame.patch)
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
