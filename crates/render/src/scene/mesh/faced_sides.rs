//! Tells real steps from the sides of lines that hang loose in a room.

use std::collections::{HashMap, HashSet};

use redlink_resources::{MapLinedef, MapSidedef, MapVertex};

use super::planes::joined_lines;

/// For the front and back of each line, whether the sector behind it has an
/// edge that faces there.
///
/// The original draws a sector's planes from the edges that face the eye. A
/// line that hangs loose, as a barrier does, can name a dummy sector on its
/// far side that has none, so nothing of that sector shows past the line.
/// Only edges joined to the line count: a dummy sector is often used again.
/// Lines joined to a one-sided wall don't hang loose.
pub(super) fn faced_sides(
    lines: &[MapLinedef],
    sides: &[MapSidedef],
    vertices: &[MapVertex],
) -> Vec<[bool; 2]> {
    let groups = joined_lines(lines, vertices);
    let edges: Vec<_> =
        lines.iter().map(|line| edges(line, sides, vertices)).collect();
    let walls: HashSet<_> = lines
        .iter()
        .zip(&groups)
        .filter(|(line, _)| line.front.is_none() || line.back.is_none())
        .map(|(_, group)| group)
        .collect();
    let mut facing = HashMap::<_, Vec<_>>::new();
    for (group, edges) in groups.iter().zip(&edges) {
        for (sector, normal) in edges.iter().flatten() {
            facing.entry((group, sector)).or_default().push(*normal);
        }
    }
    groups
        .iter()
        .zip(&edges)
        .map(|(group, edges)| {
            let Some([front, back]) = edges else { return [true; 2] };
            if walls.contains(group) {
                return [true; 2];
            }
            [(front, back), (back, front)].map(|((_, near), (far, _))| {
                facing.get(&(group, far)).is_some_and(|normals| {
                    normals.iter().any(|normal| {
                        normal.0 * near.0 + normal.1 * near.1 > 0.0
                    })
                })
            })
        })
        .collect()
}

/// The sector on the front and back of a line and the direction each side
/// faces, unless one side is missing or both name the same sector.
fn edges(
    line: &MapLinedef,
    sides: &[MapSidedef],
    vertices: &[MapVertex],
) -> Option<[(usize, (f64, f64)); 2]> {
    let (start, end) = (vertices.get(line.start)?, vertices.get(line.end)?);
    let (dx, dy) = (end.x - start.x, end.y - start.y);
    let (front, back) =
        (sides.get(line.front?)?.sector, sides.get(line.back?)?.sector);
    (front != back).then_some([(front, (dy, -dx)), (back, (-dy, dx))])
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: usize = 0;
    const STEP: usize = 1;

    fn faced(corners: &[(f64, f64)], lines: &[[usize; 2]]) -> Vec<[bool; 2]> {
        let vertices: Vec<_> =
            corners.iter().map(|&(x, y)| MapVertex { x, y }).collect();
        let sides = [ROOM, STEP].map(|sector| MapSidedef {
            sector,
            x_offset: 0,
            y_offset: 0,
            upper: None,
            lower: None,
            middle: None,
        });
        let lines: Vec<_> = lines
            .iter()
            .map(|&[start, end]| MapLinedef {
                start,
                end,
                front: Some(ROOM),
                back: Some(STEP),
                flags: 0,
                special: 0,
                tag: 0,
            })
            .collect();
        faced_sides(&lines, &sides, &vertices)
    }

    #[test]
    fn only_a_closed_step_is_seen_past_its_near_side() {
        let corners = [(0.0, 0.0), (64.0, 0.0), (64.0, 64.0), (0.0, 64.0)];

        let closed = faced(&corners, &[[0, 1], [1, 2], [2, 3], [3, 0]]);
        assert_eq!(closed, [[true; 2]; 4]);
        assert_eq!(faced(&corners, &[[0, 1]]), [[false; 2]]);
    }
}
