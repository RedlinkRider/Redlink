//! Wall quads: the upper, middle and lower spans of every line side.

use std::collections::BTreeSet;

use glam::Vec3;
use redlink_resources::{
    LumpName, MapLinedef, MapSector, MapSidedef, WallTextureCatalog,
};

use super::switches::{WallPart, switch_part};
use super::{
    HeightLimit, MaskedEdge, PlaneKind, SceneBatch, SceneError, SceneMaterial,
    SceneMaterialKind, ScenePlane, SceneVertex, Sky, SurfaceKind, SurfaceOwner,
    TextureAnchor, VertexHeight, VertexLight, WallScroll, finite_f32,
    unlimited,
};

#[allow(
    clippy::too_many_arguments,
    reason = "map graph inputs and scene outputs are kept explicit at this conversion boundary"
)]
pub(super) fn append_line_walls(
    (line_index, line): (usize, MapLinedef),
    [front_rate, back_rate]: [u32; 2],
    start: redlink_resources::MapVertex,
    end: redlink_resources::MapVertex,
    sidedefs: &[MapSidedef],
    sectors: &[MapSector],
    moving: &BTreeSet<usize>,
    sky: Option<Sky<'_>>,
    switches: &[[LumpName; 2]],
    vertices: &mut Vec<SceneVertex>,
    indices: &mut Vec<u32>,
    materials: &mut Vec<SceneMaterial>,
    batches: &mut Vec<SceneBatch>,
    textures: &WallTextureCatalog,
) -> Result<Option<PendingSwitch>, SceneError> {
    let mut builder = WallBuilder {
        vertices,
        indices,
        materials,
        batches,
        textures,
        sectors,
        moving,
        sky,
        line: line_index,
        switch_part: None,
        pending_switch: None,
        scroll_rate: front_rate,
    };
    let front = line
        .front
        .and_then(|index| sidedefs.get(index))
        .filter(|side| side.sector < sectors.len());
    let back = line
        .back
        .and_then(|index| sidedefs.get(index))
        .filter(|side| side.sector < sectors.len());

    // A press changes a texture of the line's front side only.
    builder.switch_part = front.and_then(|side| {
        switch_part(side.upper, side.middle, side.lower, switches)
            .filter(|(_, other)| textures.get(*other).is_some())
    });
    match (front, back) {
        (Some(front), Some(back)) => {
            builder.append_side(start, end, front, back.sector, line.flags)?;
            builder.switch_part = None;
            builder.scroll_rate = back_rate;
            builder.append_side(end, start, back, front.sector, line.flags)?;
        }
        (Some(side), None) => {
            builder.append_middle(start, end, side, line.flags)?;
        }
        (None, Some(side)) => {
            builder.scroll_rate = back_rate;
            builder.append_middle(end, start, side, line.flags)?;
        }
        (None, None) => {}
    }
    Ok(builder.pending_switch)
}

/// Indices of one wall quad.
pub(super) const QUAD_INDICES: u32 = 6;

/// A switch surface found while its line's walls were appended.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct PendingSwitch {
    /// First index of the surface's quad.
    pub(super) first_index: u32,
    pub(super) toggled_material: usize,
}

/// Vertical extent and texture pegging of one wall quad.
#[derive(Clone, Copy, Debug)]
pub(super) struct WallSpan {
    pub(super) bottom: VertexHeight,
    pub(super) top: VertexHeight,
    pub(super) anchor: ScenePlane,
    /// Map units added to the anchor plane height.
    pub(super) anchor_offset: i32,
    /// Whether the texture height is also added, once the texture is known.
    pub(super) anchor_above_texture: bool,
    /// Whether the span shows the sky instead of its texture's pixels.
    pub(super) sky: bool,
    /// Which texture of its side the span shows.
    pub(super) part: WallPart,
}

pub(super) struct WallBuilder<'a> {
    pub(super) vertices: &'a mut Vec<SceneVertex>,
    pub(super) indices: &'a mut Vec<u32>,
    pub(super) materials: &'a mut Vec<SceneMaterial>,
    pub(super) batches: &'a mut Vec<SceneBatch>,
    pub(super) textures: &'a WallTextureCatalog,
    pub(super) sectors: &'a [MapSector],
    /// Sectors whose planes can move; their spans exist even when empty.
    pub(super) moving: &'a BTreeSet<usize>,
    pub(super) sky: Option<Sky<'a>>,
    /// Linedef whose walls are being appended.
    pub(super) line: usize,
    /// Part of the side being appended that a switch press changes, with
    /// its replacement texture.
    pub(super) switch_part: Option<(WallPart, LumpName)>,
    pub(super) pending_switch: Option<PendingSwitch>,
    pub(super) scroll_rate: u32,
}

impl WallBuilder<'_> {
    fn append_middle(
        &mut self,
        start: redlink_resources::MapVertex,
        end: redlink_resources::MapVertex,
        side: &MapSidedef,
        flags: u32,
    ) -> Result<(), SceneError> {
        let Some(material) = side.middle else {
            return self.append_sky_above(start, end, side, None);
        };
        self.texture(material)?;
        let sector = side.sector;
        let lower_unpegged = flags & 0x10 != 0;
        let span = WallSpan {
            bottom: unlimited(ScenePlane::floor(sector)),
            top: unlimited(ScenePlane::ceiling(sector)),
            anchor: if lower_unpegged {
                ScenePlane::floor(sector)
            } else {
                ScenePlane::ceiling(sector)
            },
            anchor_offset: side.y_offset,
            anchor_above_texture: lower_unpegged,
            sky: false,
            part: WallPart::Middle,
        };
        self.append_span(start, end, span, side, material)?;
        self.append_sky_above(start, end, side, None)
    }

    /// Closes the gap between a sky sector's own ceiling and the height
    /// its sky is drawn at, on one side of a line.
    ///
    /// The sky of connected sky sectors is drawn at their highest ceiling
    /// (see [`sky_group_tops`]). Classic Doom shows sky above a one-sided
    /// wall and above a neighbour without sky, from the sector's own
    /// ceiling. Across a line to a neighbour with sky it clips the view at
    /// that neighbour's ceiling only when the two light levels differ,
    /// because only then does it start a new ceiling plane there; with
    /// equal light the view stays open. It also clips where the opening
    /// is closed: the neighbour's floor at or above this ceiling, or its
    /// ceiling at or below this floor. Light levels and heights are
    /// compared as the map starts.
    fn append_sky_above(
        &mut self,
        start: redlink_resources::MapVertex,
        end: redlink_resources::MapVertex,
        side: &MapSidedef,
        opposite: Option<usize>,
    ) -> Result<(), SceneError> {
        let Some(sky) = self.sky else { return Ok(()) };
        let Some(top) = sky.top(side.sector) else { return Ok(()) };
        let from = match opposite.filter(|other| sky.top(*other).is_some()) {
            Some(other) => {
                let (Some(here), Some(there)) =
                    (self.sectors.get(side.sector), self.sectors.get(other))
                else {
                    return Ok(());
                };
                let closed = there.floor_height >= here.ceiling_height
                    || there.ceiling_height <= here.floor_height;
                if here.light_level == there.light_level && !closed {
                    return Ok(());
                }
                other
            }
            None => side.sector,
        };
        let span = WallSpan {
            bottom: VertexHeight {
                plane: ScenePlane::ceiling(from),
                limit: HeightLimit::AtMost(ScenePlane::ceiling(top)),
            },
            top: unlimited(ScenePlane::ceiling(top)),
            anchor: ScenePlane::ceiling(top),
            anchor_offset: 0,
            anchor_above_texture: false,
            sky: true,
            part: WallPart::Top,
        };
        self.append_span(start, end, span, side, sky.texture)
    }

    /// Appends the lower and upper spans of one side of a two-sided line.
    ///
    /// Each span runs between this side's plane and the opposite sector's
    /// plane, limited so it collapses instead of inverting when the
    /// opposite plane passes this one.
    fn append_side(
        &mut self,
        start: redlink_resources::MapVertex,
        end: redlink_resources::MapVertex,
        side: &MapSidedef,
        opposite: usize,
        flags: u32,
    ) -> Result<(), SceneError> {
        let sector = side.sector;
        if let Some(material) = side.lower {
            let span = WallSpan {
                bottom: unlimited(ScenePlane::floor(sector)),
                top: VertexHeight {
                    plane: ScenePlane::floor(opposite),
                    limit: HeightLimit::AtLeast(ScenePlane::floor(sector)),
                },
                anchor: if flags & 0x10 != 0 {
                    ScenePlane::ceiling(sector)
                } else {
                    ScenePlane::floor(opposite)
                },
                anchor_offset: side.y_offset,
                anchor_above_texture: false,
                sky: false,
                part: WallPart::Bottom,
            };
            self.append_span(start, end, span, side, material)?;
        }
        let both_sky = self.sky.is_some_and(|sky| {
            sky.top(sector).is_some() && sky.top(opposite).is_some()
        });
        self.append_sky_above(start, end, side, Some(opposite))?;
        // Between two sky ceilings classic Doom draws no upper texture.
        if !both_sky && let Some(material) = side.upper {
            let upper_unpegged = flags & 0x08 != 0;
            let span = WallSpan {
                bottom: VertexHeight {
                    plane: ScenePlane::ceiling(opposite),
                    limit: HeightLimit::AtMost(ScenePlane::ceiling(sector)),
                },
                top: unlimited(ScenePlane::ceiling(sector)),
                anchor: if upper_unpegged {
                    ScenePlane::ceiling(sector)
                } else {
                    ScenePlane::ceiling(opposite)
                },
                anchor_offset: side.y_offset,
                anchor_above_texture: !upper_unpegged,
                sky: false,
                part: WallPart::Top,
            };
            self.append_span(start, end, span, side, material)?;
        }
        if let Some(material) = side.middle {
            self.append_masked(start, end, side, opposite, flags, material)?;
        }
        Ok(())
    }

    fn texture(
        &self,
        name: LumpName,
    ) -> Result<&redlink_resources::IndexedImage, SceneError> {
        self.textures.get(name).ok_or(SceneError::MissingWallTexture(name))
    }

    /// Initial map height of a plane.
    fn plane_height(&self, plane: ScenePlane) -> i32 {
        self.sectors.get(plane.sector).map_or(0, |sector| match plane.kind {
            PlaneKind::Floor => sector.floor_height,
            PlaneKind::Ceiling => sector.ceiling_height,
        })
    }

    fn vertex_height(&self, height: VertexHeight) -> i32 {
        let value = self.plane_height(height.plane);
        match height.limit {
            HeightLimit::None => value,
            HeightLimit::AtMost(plane) => value.min(self.plane_height(plane)),
            HeightLimit::AtLeast(plane) => value.max(self.plane_height(plane)),
        }
    }

    fn may_move(&self, span: WallSpan) -> bool {
        [span.bottom, span.top].iter().any(|height| {
            let limit = match height.limit {
                HeightLimit::None => None,
                HeightLimit::AtMost(plane) | HeightLimit::AtLeast(plane) => {
                    Some(plane.sector)
                }
            };
            self.moving.contains(&height.plane.sector)
                || limit.is_some_and(|sector| self.moving.contains(&sector))
        })
    }

    /// Appends one wall quad seen from the right-hand side of `start` to
    /// `end`.
    ///
    /// Callers pass a back side with its endpoints swapped, so `start` is
    /// always the viewer's left edge and texture columns always advance from
    /// it. This matches classic Doom, where no side is drawn mirrored.
    ///
    /// A span with no height at load time is kept only when an adjacent
    /// sector can move; the renderer resolves its live height.
    pub(super) fn append_span(
        &mut self,
        start: redlink_resources::MapVertex,
        end: redlink_resources::MapVertex,
        span: WallSpan,
        side: &MapSidedef,
        material_name: LumpName,
    ) -> Result<(), SceneError> {
        let bottom = self.vertex_height(span.bottom);
        let top = self.vertex_height(span.top);
        if (bottom >= top && !self.may_move(span))
            || (start.x == end.x && start.y == end.y)
        {
            return Ok(());
        }
        let texture = self.texture(material_name)?;
        let texture_width = f32::from(texture.width);
        let texture_height = f32::from(texture.height);
        let anchor_offset = span.anchor_offset
            + if span.anchor_above_texture {
                i32::from(texture.height)
            } else {
                0
            };
        let anchor = self.plane_height(span.anchor) + anchor_offset;
        let x1 = finite_f32("vertex X", start.x)?;
        let z1 = -finite_f32("vertex Y", start.y)?;
        let x2 = finite_f32("vertex X", end.x)?;
        let z2 = -finite_f32("vertex Y", end.y)?;
        let length = ((x2 - x1).powi(2) + (z2 - z1).powi(2)).sqrt();
        let bottom_f32 = bottom as f32;
        let top_f32 = top as f32;
        let u0 = side.x_offset as f32 / texture_width;
        let u1 = (side.x_offset as f32 + length) / texture_width;
        let v_bottom = (anchor as f32 - bottom_f32) / texture_height;
        let v_top = (anchor as f32 - top_f32) / texture_height;
        let texture_anchor = Some(TextureAnchor {
            plane: span.anchor,
            offset: anchor_offset as f32,
            texture_height,
        });
        let light = VertexLight {
            sector: side.sector,
            surface: if span.sky {
                SurfaceKind::Sky
            } else {
                wall_surface(start, end)
            },
        };
        let vertex = |x, z, y, u, v, height| SceneVertex {
            position: Vec3::new(x, y, z),
            uv: [u, v],
            height,
            texture_anchor,
            masked: None,
            light,
            owner: SurfaceOwner::Line(self.line),
            wall_scroll: WallScroll {
                texels_per_tic: self.scroll_rate,
                texture_width: texture_width as u16,
            },
        };
        self.push_quad(
            [
                vertex(x1, z1, bottom_f32, u0, v_bottom, span.bottom),
                vertex(x2, z2, bottom_f32, u1, v_bottom, span.bottom),
                vertex(x2, z2, top_f32, u1, v_top, span.top),
                vertex(x1, z1, top_f32, u0, v_top, span.top),
            ],
            material_name,
            // The sky replaces the upper texture, so no switch shows there.
            (!span.sky).then_some(span.part),
        )
    }

    /// Appends the masked middle texture of one side of a two-sided line,
    /// seen from the right-hand side of `start` to `end`.
    ///
    /// Classic Doom draws it once, without vertical tiling, hanging from
    /// the lower ceiling or, on a lower-unpegged line, standing on the
    /// higher floor, clipped to the opening. Transparent texels are
    /// discarded by the renderer. An opening closed at load time gets no
    /// texture unless one of the sectors can move.
    fn append_masked(
        &mut self,
        start: redlink_resources::MapVertex,
        end: redlink_resources::MapVertex,
        side: &MapSidedef,
        opposite: usize,
        flags: u32,
        material_name: LumpName,
    ) -> Result<(), SceneError> {
        if start.x == end.x && start.y == end.y {
            return Ok(());
        }
        let texture = self.texture(material_name)?;
        let texture_width = f32::from(texture.width);
        let texture_height = f32::from(texture.height);
        let on_floor = flags & 0x10 != 0;
        let edge = |bottom| MaskedEdge {
            sectors: [side.sector, opposite],
            on_floor,
            top_offset: side.y_offset as f32
                + if on_floor { texture_height } else { 0.0 },
            texture_height,
            bottom,
        };
        let initial = |sector: usize, kind| {
            let sector = self.sectors.get(sector)?;
            Some(match kind {
                PlaneKind::Floor => sector.floor_height,
                PlaneKind::Ceiling => sector.ceiling_height,
            } as f32)
        };
        let (Some((bottom, top_of_texture)), Some((top, _))) = (
            edge(true).resolve_with(initial),
            edge(false).resolve_with(initial),
        ) else {
            return Ok(());
        };
        let may_move = [side.sector, opposite]
            .iter()
            .any(|sector| self.moving.contains(sector));
        if bottom >= top && !may_move {
            return Ok(());
        }
        let x1 = finite_f32("vertex X", start.x)?;
        let z1 = -finite_f32("vertex Y", start.y)?;
        let x2 = finite_f32("vertex X", end.x)?;
        let z2 = -finite_f32("vertex Y", end.y)?;
        let length = ((x2 - x1).powi(2) + (z2 - z1).powi(2)).sqrt();
        let u0 = side.x_offset as f32 / texture_width;
        let u1 = (side.x_offset as f32 + length) / texture_width;
        let light = VertexLight {
            sector: side.sector,
            surface: wall_surface(start, end),
        };
        let placeholder = unlimited(ScenePlane::floor(side.sector));
        let vertex = |x, z, y: f32, u, is_bottom| SceneVertex {
            position: Vec3::new(x, y, z),
            uv: [u, (top_of_texture - y) / texture_height],
            height: placeholder,
            texture_anchor: None,
            masked: Some(edge(is_bottom)),
            light,
            owner: SurfaceOwner::Line(self.line),
            wall_scroll: WallScroll {
                texels_per_tic: self.scroll_rate,
                texture_width: texture_width as u16,
            },
        };
        self.push_quad(
            [
                vertex(x1, z1, bottom, u0, true),
                vertex(x2, z2, bottom, u1, true),
                vertex(x2, z2, top, u1, false),
                vertex(x1, z1, top, u0, false),
            ],
            material_name,
            Some(WallPart::Middle),
        )
    }

    /// Appends a quad given as bottom-left, bottom-right, top-right and
    /// top-left corners. `part` is the side texture it shows, if any; the
    /// quad of the side's switch part becomes the line's switch surface.
    fn push_quad(
        &mut self,
        corners: [SceneVertex; 4],
        material_name: LumpName,
        part: Option<WallPart>,
    ) -> Result<(), SceneError> {
        let base = u32::try_from(self.vertices.len())
            .map_err(|_| SceneError::TooManyVertices)?;
        if let Some((switch_part, other)) = self.switch_part
            && part == Some(switch_part)
        {
            self.pending_switch = Some(PendingSwitch {
                first_index: u32::try_from(self.indices.len())
                    .map_err(|_| SceneError::TooManyVertices)?,
                toggled_material: self.material_index(other),
            });
        }
        self.vertices.extend(corners);
        self.indices.extend([
            base,
            base + 1,
            base + 2,
            base,
            base + 2,
            base + 3,
        ]);
        let material = self.material_index(material_name);
        self.push_batch(material, QUAD_INDICES)
    }

    fn material_index(&mut self, name: LumpName) -> usize {
        let key = SceneMaterial { name, kind: SceneMaterialKind::Wall };
        self.materials
            .iter()
            .position(|material| *material == key)
            .unwrap_or_else(|| {
                self.materials.push(key);
                self.materials.len() - 1
            })
    }

    fn push_batch(
        &mut self,
        material: usize,
        count: u32,
    ) -> Result<(), SceneError> {
        if let Some(last) = self.batches.last_mut()
            && last.material == material
        {
            last.index_count = last
                .index_count
                .checked_add(count)
                .ok_or(SceneError::TooManyVertices)?;
            return Ok(());
        }
        let first_index = u32::try_from(self.indices.len())
            .map_err(|_| SceneError::TooManyVertices)?
            - count;
        self.batches.push(SceneBatch {
            material,
            first_index,
            index_count: count,
        });
        Ok(())
    }
}

/// Classic wall contrast: walls along the map X axis are one light step
/// darker and walls along the Y axis one step brighter.
fn wall_surface(
    start: redlink_resources::MapVertex,
    end: redlink_resources::MapVertex,
) -> SurfaceKind {
    if start.y == end.y {
        SurfaceKind::DarkWall
    } else if start.x == end.x {
        SurfaceKind::BrightWall
    } else {
        SurfaceKind::Wall
    }
}
