//! Finds the visible ceiling behind classic self-referencing segs.

use redlink_resources::{MapLinedef, MapSeg, MapSidedef, MapVertex};

pub(super) struct Boundaries {
    self_referencing: Vec<bool>,
    edges: Vec<Boundary>,
}

struct Boundary {
    start: MapVertex,
    end: MapVertex,
    front: Option<usize>,
    back: Option<usize>,
}

impl Boundaries {
    pub(super) fn new(
        lines: &[MapLinedef],
        sides: &[MapSidedef],
        vertices: &[MapVertex],
    ) -> Self {
        let sector = |side: Option<usize>| {
            side.and_then(|index| sides.get(index)).map(|side| side.sector)
        };
        let mut self_referencing = Vec::with_capacity(lines.len());
        let mut edges = Vec::new();
        for line in lines {
            let front = sector(line.front);
            let back = sector(line.back);
            self_referencing.push(front.is_some() && front == back);
            if front != back
                && let (Some(&start), Some(&end)) =
                    (vertices.get(line.start), vertices.get(line.end))
            {
                edges.push(Boundary { start, end, front, back });
            }
        }
        Self { self_referencing, edges }
    }

    /// The interior sample of a convex leaf can see through a linedef
    /// that names the same sector on both sides. Require the nearest real
    /// boundaries on both axes to identify the same enclosing sector.
    pub(super) fn for_self_referencing_leaf(
        &self,
        segs: &[MapSeg],
        polygon: &[MapVertex],
    ) -> Option<usize> {
        let mut lines = segs.iter().filter_map(|seg| seg.linedef).peekable();
        lines.peek()?;
        if !lines.all(|index| self.self_referencing.get(index) == Some(&true)) {
            return None;
        }
        let count = u32::try_from(polygon.len()).ok().map(f64::from)?;
        let interior = MapVertex {
            x: polygon.iter().map(|point| point.x).sum::<f64>() / count,
            y: polygon.iter().map(|point| point.y).sum::<f64>() / count,
        };
        let sector = self.enclosing_sector(interior, Axis::Horizontal)?;
        (self.enclosing_sector(interior, Axis::Vertical) == Some(sector))
            .then_some(sector)
    }

    fn enclosing_sector(&self, point: MapVertex, axis: Axis) -> Option<usize> {
        let (along, across) = axis.coordinates(point);
        let mut before = Crossing::default();
        let mut after = Crossing::default();
        for edge in &self.edges {
            let (start, low) = axis.coordinates(edge.start);
            let (end, high) = axis.coordinates(edge.end);
            // Half-open intervals count ordinary shared vertices once.
            if (low > across) == (high > across) {
                continue;
            }
            let at = start + (end - start) * (across - low) / (high - low);
            let offset = along - at;
            if offset.abs() <= 1e-6 {
                return None;
            }
            let front = (offset.is_sign_positive() == (high > low))
                ^ matches!(axis, Axis::Vertical);
            let sector = if front { edge.front } else { edge.back };
            let nearest = if offset > 0.0 { &mut before } else { &mut after };
            nearest.include(offset.abs(), sector);
        }
        let sector = before.sector?;
        (after.sector == Some(sector)).then_some(sector)
    }
}

#[derive(Clone, Copy)]
enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    fn coordinates(self, point: MapVertex) -> (f64, f64) {
        match self {
            Self::Horizontal => (point.x, point.y),
            Self::Vertical => (point.y, point.x),
        }
    }
}

struct Crossing {
    distance: f64,
    sector: Option<usize>,
}

impl Default for Crossing {
    fn default() -> Self {
        Self { distance: f64::INFINITY, sector: None }
    }
}

impl Crossing {
    fn include(&mut self, distance: f64, sector: Option<usize>) {
        const TOLERANCE: f64 = 1e-6;
        if distance < self.distance - TOLERANCE {
            *self = Self { distance, sector };
        } else if (distance - self.distance).abs() <= TOLERANCE
            && self.sector != sector
        {
            self.sector = None;
        }
    }
}

#[cfg(test)]
mod tests;
