//! Renderer-neutral access to strictly assembled Doom maps.

use crustywad::map::Map;

/// Source representation used by an assembled map.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum MapFormat {
    /// Classic Doom binary map records.
    Doom,
    /// Hexen binary map records.
    Hexen,
    /// Universal Doom Map Format text records.
    Udmf,
    /// Doom 64 nested-WAD map records.
    Doom64,
    /// A newer parser format not yet named by this Redlink version.
    Unknown,
}

/// A validated, assembled map graph independent of GPU state and gameplay.
///
/// The parser representation remains private so Redlink can expose consumers
/// incrementally without making a third-party graph part of its public API.
#[derive(Debug, Clone)]
pub struct DecodedMap {
    inner: Map,
}

impl DecodedMap {
    /// Map marker name, such as `E1M1` or `MAP01`.
    #[must_use]
    pub fn name(&self) -> &str {
        self.inner.name()
    }

    /// Source map representation detected during assembly.
    #[must_use]
    pub fn format(&self) -> MapFormat {
        match self.inner.format() {
            crustywad::map::MapFormat::Doom => MapFormat::Doom,
            crustywad::map::MapFormat::Hexen => MapFormat::Hexen,
            crustywad::map::MapFormat::Udmf => MapFormat::Udmf,
            crustywad::map::MapFormat::Doom64 => MapFormat::Doom64,
            _ => MapFormat::Unknown,
        }
    }

    /// Number of map vertices.
    #[must_use]
    pub fn vertex_count(&self) -> usize {
        self.inner.vertices().len()
    }

    /// Number of map lines.
    #[must_use]
    pub fn linedef_count(&self) -> usize {
        self.inner.linedefs().len()
    }

    /// Number of map sectors.
    #[must_use]
    pub fn sector_count(&self) -> usize {
        self.inner.sectors().len()
    }

    /// Number of map things, including player starts.
    #[must_use]
    pub fn thing_count(&self) -> usize {
        self.inner.things().len()
    }
}

impl From<Map> for DecodedMap {
    fn from(inner: Map) -> Self {
        Self { inner }
    }
}
