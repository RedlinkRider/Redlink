use redlink_resources::{MapSeg, MapVertex};

/// Reconstructs a subsector boundary from its ordered BSP segs.
///
/// BSP subsectors contain boundary edges, including edges introduced by the
/// partitioning process. They must be followed as an edge chain; constructing
/// a convex hull from their points can bridge gaps or invent geometry.
pub(crate) fn subsector_polygon(
    segs: &[MapSeg],
    vertices: &[MapVertex],
) -> Option<Vec<MapVertex>> {
    let first = segs.first()?;
    let first_vertex = *vertices.get(first.start)?;
    let mut polygon = Vec::with_capacity(segs.len());
    polygon.push(first_vertex);
    polygon.push(*vertices.get(first.end)?);
    let mut expected = first.end;

    for seg in segs.iter().skip(1) {
        if seg.start != expected {
            return None;
        }
        polygon.push(*vertices.get(seg.end)?);
        expected = seg.end;
    }

    if expected != first.start || polygon.len() < 4 {
        return None;
    }
    polygon.pop();
    if signed_area(&polygon) == 0.0 {
        return None;
    }
    Some(polygon)
}

fn signed_area(polygon: &[MapVertex]) -> f64 {
    polygon
        .iter()
        .zip(polygon.iter().cycle().skip(1))
        .take(polygon.len())
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum::<f64>()
        * 0.5
}
