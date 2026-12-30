//! Measures the tables that say how a translucent picture mixes with what is
//! behind it. Source: Boom's `tranmap` and `R_InitTranMap`; ID24's `Tranmap`.

use tracing::warn;

use super::Palette;
use crate::{LumpName, ResourceStore};

/// A row for every color behind, with the mixed color for every color in
/// front.
const TABLE_SIZE: usize = 256 * 256;
const DEFAULT_TABLE: &str = "TRANMAP";

/// How much of a translucent picture and of what is behind it shows. The
/// shares may add up to more than 1, which makes the picture glow.
///
/// ```
/// use redlink_resources::Translucency;
///
/// assert_eq!(Translucency::default(), Translucency { front: 0.66, back: 0.34 });
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Translucency {
    /// Share of the picture itself, from 0 to 1.
    pub front: f32,
    /// Share of what is behind it, from 0 to 1.
    pub back: f32,
}

impl Default for Translucency {
    /// Boom's `tran_filter_pct`, 66%.
    fn default() -> Self {
        Self { front: 0.66, back: 0.34 }
    }
}

impl ResourceStore {
    /// How a translucent picture mixes unless it names a table of its own: as
    /// in the `TRANMAP` lump, or by Boom's default without one.
    ///
    /// ```no_run
    /// use redlink_resources::{LumpName, ResourceStore};
    ///
    /// let (store, _) = ResourceStore::mount_iwad("DOOM2.WAD")?;
    /// let (_, palette) = store.decode_game_palettes()?;
    /// let usual = store.default_translucency(&palette);
    /// let own = store.translucency(LumpName::parse("GLOWMAP")?, &palette);
    /// println!("{:?}", own.unwrap_or(usual));
    /// assert!(!store.is_mixing_table(LumpName::parse("PLAYPAL")?));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn default_translucency(&self, palette: &Palette) -> Translucency {
        LumpName::parse(DEFAULT_TABLE)
            .ok()
            .filter(|&name| self.find_latest_patch(name).is_some())
            .and_then(|name| self.translucency(name, palette))
            .unwrap_or_default()
    }

    /// How the mixing table in the lump `name` mixes colors of `palette`.
    /// `None`, with a warning in the log, if it is not such a table. See the
    /// [example](Self::default_translucency).
    #[must_use]
    pub fn translucency(
        &self,
        name: LumpName,
        palette: &Palette,
    ) -> Option<Translucency> {
        let measured =
            self.mixing_table(name).and_then(|table| measure(table, palette));
        if measured.is_none() {
            warn!(lump = %name, "no such table of mixed colors");
        }
        measured
    }

    /// Whether the lump `name` has the size of a mixing table. See the
    /// [example](Self::default_translucency).
    #[must_use]
    pub fn is_mixing_table(&self, name: LumpName) -> bool {
        self.mixing_table(name).is_some()
    }

    /// Whether `name` stands for a mixing table where a map may name one.
    pub(super) fn names_mixing_table(&self, name: LumpName) -> bool {
        name.as_str() == DEFAULT_TABLE || self.is_mixing_table(name)
    }

    fn mixing_table(&self, name: LumpName) -> Option<&[u8]> {
        let bytes = self.bytes(self.find_latest_patch(name)?).ok()?;
        (bytes.len() == TABLE_SIZE).then_some(bytes)
    }
}

/// The shares that come closest to the colors of `table`, by least squares.
/// `None` for a palette whose colors do not tell front from back.
fn measure(table: &[u8], palette: &Palette) -> Option<Translucency> {
    let colors: Vec<[f64; 3]> = (0..=u8::MAX)
        .map(|index| palette.color(index).map(f64::from))
        .collect();
    let [mut front_front, mut front_back, mut back_back] = [0.0; 3];
    let [mut front_mixed, mut back_mixed] = [0.0; 2];
    let (rows, _) = table.as_chunks::<256>();
    for (back, row) in colors.iter().zip(rows) {
        for (front, &mixed) in colors.iter().zip(row) {
            let mixed = palette.color(mixed).map(f64::from);
            for ((front, back), mixed) in front.iter().zip(back).zip(mixed) {
                front_front += front * front;
                front_back += front * back;
                back_back += back * back;
                front_mixed += front * mixed;
                back_mixed += back * mixed;
            }
        }
    }
    let scale = front_front * back_back - front_back * front_back;
    let share = |value: f64| {
        let share = value / scale;
        share.is_finite().then_some(share.clamp(0.0, 1.0) as f32)
    };
    Some(Translucency {
        front: share(front_mixed * back_back - back_mixed * front_back)?,
        back: share(back_mixed * front_front - front_mixed * front_back)?,
    })
}
