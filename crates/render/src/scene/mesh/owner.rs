//! What map element a scene surface belongs to, and its compact ID.
//!
//! IDs interleave lines and subsectors so the visible-surface bitset stays
//! about as small as the map: line `i` is `2i`, subsector `i` is `2i + 1`.

/// The map element a scene vertex belongs to.
///
/// ```
/// use redlink_render::mesh::SurfaceOwner;
///
/// let id = SurfaceOwner::Line(7).id().ok_or("too large")?;
/// assert_eq!(SurfaceOwner::from_id(id), SurfaceOwner::Line(7));
/// # Ok::<(), &str>(())
/// ```
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum SurfaceOwner {
    /// A wall or masked middle texture of this linedef.
    Line(usize),
    /// A floor or ceiling of this subsector.
    Subsector(usize),
}

impl SurfaceOwner {
    /// The renderer surface ID, or `None` when the index does not fit below the
    /// reserved `u32::MAX`. See the [example](Self).
    #[must_use]
    pub fn id(self) -> Option<u32> {
        let (index, tag) = match self {
            Self::Line(index) => (index, 0),
            Self::Subsector(index) => (index, 1),
        };
        let id = u32::try_from(index.checked_mul(2)?.checked_add(tag)?).ok()?;
        (id != u32::MAX).then_some(id)
    }

    /// The owner a surface ID was made from. See the [example](Self).
    #[must_use]
    pub fn from_id(id: u32) -> Self {
        let index = (id / 2) as usize;
        if id.is_multiple_of(2) {
            Self::Line(index)
        } else {
            Self::Subsector(index)
        }
    }
}

#[cfg(test)]
mod tests;
