//! Placement helpers that keep screen items from covering each other.

/// Where an item sits across the viewport, resolved once its width is known.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScreenAnchor {
    /// Its left edge this far from the viewport's.
    Left(f32),
    /// Its centre this far right of the viewport's.
    Center(f32),
    /// Its right edge this far from the viewport's.
    Right(f32),
}

impl ScreenAnchor {
    /// The item's left edge in a viewport `viewport_width` wide.
    #[must_use]
    pub fn x(self, viewport_width: f32, width: f32) -> f32 {
        match self {
            Self::Left(inset) => inset,
            Self::Center(offset) => (viewport_width - width) * 0.5 + offset,
            Self::Right(inset) => viewport_width - inset - width,
        }
    }
}

/// Stacks rows down a screen, a gap apart, above a space held at the
/// bottom, so that no row covers another.
#[derive(Clone, Copy, Debug)]
pub struct ScreenColumn {
    next: f32,
    bottom: f32,
    gap: f32,
}

impl ScreenColumn {
    /// A column from `top` down to `bottom`.
    #[must_use]
    pub const fn new(top: f32, bottom: f32, gap: f32) -> Self {
        Self { next: top, bottom, gap }
    }

    /// Holds `height` at the bottom, a gap below the rows, and returns its
    /// top, or `None` when the rows already reach it.
    pub fn hold_bottom(&mut self, height: f32) -> Option<f32> {
        let top = self.bottom - height;
        if top - self.gap < self.next {
            return None;
        }
        self.bottom = top - self.gap;
        Some(top)
    }

    /// Whether rows of `heights` would all still fit, stacked from here.
    #[must_use]
    pub fn fits(&self, heights: &[f32]) -> bool {
        let rows: f32 = heights.iter().map(|height| height + self.gap).sum();
        self.next + rows - self.gap <= self.bottom
    }

    /// Places a row of `height` and returns its top, or `None` when it
    /// does not fit.
    pub fn place(&mut self, height: f32) -> Option<f32> {
        if !self.fits(&[height]) {
            return None;
        }
        let top = self.next;
        self.next += height + self.gap;
        Some(top)
    }
}
