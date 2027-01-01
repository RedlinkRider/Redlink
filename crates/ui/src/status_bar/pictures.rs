//! Which pictures the status bars of a WAD can show.

use std::collections::BTreeSet;

use redlink_resources::{
    LumpName, Namespace, ResourceStore, StatusBarElement, StatusBarElementKind,
    StatusBars,
};

use super::carousel::StatusBarIcon;
use super::fonts::{classic_letter_names, letter_names, number_glyph_names};
use super::layout::{FACE_BACKGROUND, GREEN};
use crate::Face;

/// The pictures that the status bars of a WAD can show, as far as the mounted
/// WADs have them.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct StatusBarPictures {
    pub pictures: BTreeSet<LumpName>,
    /// Those in other colors, each with its palette translation.
    pub translated: BTreeSet<[LumpName; 2]>,
    /// The flats beside the bars.
    pub flats: BTreeSet<LumpName>,
}

impl StatusBarPictures {
    /// Those of the last mounted `SBARDEF` lump; none without one.
    #[must_use]
    pub fn new(resources: &ResourceStore) -> Self {
        let mut found = Self::default();
        let Some(bars) = resources.status_bars() else { return found };
        let known = Known::new(resources, bars);
        for bar in &bars.bars {
            let flat = bar.flat.filter(|&flat| {
                resources.find(Namespace::Flats, flat).is_some()
            });
            found.flats.extend(flat);
            found.add(resources, &bar.elements, &known);
        }
        found
    }

    fn add(
        &mut self,
        resources: &ResourceStore,
        elements: &[StatusBarElement],
        known: &Known,
    ) {
        for element in elements {
            for name in known.names(&element.kind) {
                if !exists(resources, name) {
                    continue;
                }
                self.pictures.insert(name);
                let is_widget =
                    matches!(element.kind, StatusBarElementKind::Widget { .. });
                let green = LumpName::parse(GREEN).ok().filter(|_| is_widget);
                let tables = element.translation.into_iter().chain(green);
                self.translated.extend(tables.map(|table| [name, table]));
            }
            self.add(resources, &element.children, known);
        }
    }
}

fn exists(resources: &ResourceStore, name: LumpName) -> bool {
    [Namespace::Global, Namespace::Sprites, Namespace::Patches]
        .into_iter()
        .any(|space| resources.find(space, name).is_some())
}

/// The names of pictures that many elements share.
struct Known {
    /// Those of each font.
    numbers: Vec<Vec<LumpName>>,
    letters: Vec<Vec<LumpName>>,
    faces: Vec<LumpName>,
    weapons: Vec<LumpName>,
}

impl Known {
    fn new(resources: &ResourceStore, bars: &StatusBars) -> Self {
        let numbers = bars.number_fonts.iter();
        let letters = bars.hud_fonts.iter();
        let game = resources.game_definitions();
        let weapons = game.weapon_types().filter_map(|weapon| {
            let icon = game.weapon(weapon).choice.icon;
            let held = game.held_picture(weapon);
            Some(StatusBarIcon::new(game.weapon_number(weapon)?, icon, held))
        });
        Self {
            weapons: weapons.flat_map(StatusBarIcon::names).collect(),
            numbers: numbers
                .map(|font| number_glyph_names(&font.stem).collect())
                .collect(),
            letters: letters
                .map(|font| {
                    let mut names: Vec<_> = letter_names(&font.stem).collect();
                    if !names.iter().any(|&it| exists(resources, it)) {
                        names = classic_letter_names().collect();
                    }
                    names
                })
                .collect(),
            faces: Face::picture_names().collect(),
        }
    }

    fn names(&self, kind: &StatusBarElementKind) -> Vec<LumpName> {
        use StatusBarElementKind as Kind;

        let of = |fonts: &[Vec<_>], font: usize| {
            fonts.get(font).cloned().unwrap_or_default()
        };
        match kind {
            Kind::Graphic { patch, .. } => vec![*patch],
            Kind::Animation { frames } => {
                frames.iter().map(|it| it.patch).collect()
            }
            Kind::Face { .. } => self.faces.clone(),
            Kind::FaceBackground { .. } => {
                LumpName::parse(FACE_BACKGROUND).into_iter().collect()
            }
            Kind::Number { font, .. } => of(&self.numbers, *font),
            Kind::Text { font, .. } | Kind::Widget { font, .. } => {
                of(&self.letters, *font)
            }
            Kind::Carousel => self.weapons.clone(),
            _ => Vec::new(),
        }
    }
}
