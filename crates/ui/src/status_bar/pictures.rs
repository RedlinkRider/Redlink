//! Which pictures the status bars of a WAD can show.

use std::collections::BTreeSet;

use redlink_resources::{
    LumpName, Namespace, ResourceStore, StatusBarElement, StatusBarElementKind,
};

use super::fonts::number_glyph_names;
use super::layout::FACE_BACKGROUND;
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
        let mut fonts: Vec<Vec<_>> = Vec::new();
        for font in &bars.number_fonts {
            fonts.push(number_glyph_names(&font.stem).collect());
        }
        let faces: Vec<_> = Face::picture_names().collect();
        for bar in &bars.bars {
            let flat = bar.flat.filter(|&flat| {
                resources.find(Namespace::Flats, flat).is_some()
            });
            found.flats.extend(flat);
            found.add(resources, &bar.elements, &fonts, &faces);
        }
        found
    }

    fn add(
        &mut self,
        resources: &ResourceStore,
        elements: &[StatusBarElement],
        fonts: &[Vec<LumpName>],
        faces: &[LumpName],
    ) {
        use StatusBarElementKind as Kind;

        for element in elements {
            let background = LumpName::parse(FACE_BACKGROUND).ok();
            let names = match &element.kind {
                Kind::Graphic { patch, .. } => std::slice::from_ref(patch),
                Kind::Face { .. } => faces,
                Kind::FaceBackground { .. } => background.as_slice(),
                Kind::Number { font, .. } => {
                    fonts.get(*font).map_or(&[][..], Vec::as_slice)
                }
                _ => &[],
            };
            let spaces =
                [Namespace::Global, Namespace::Sprites, Namespace::Patches];
            for &name in names {
                if !spaces.iter().any(|&it| resources.find(it, name).is_some())
                {
                    continue;
                }
                self.pictures.insert(name);
                self.translated
                    .extend(element.translation.map(|table| [name, table]));
            }
            self.add(resources, &element.children, fonts, faces);
        }
    }
}
