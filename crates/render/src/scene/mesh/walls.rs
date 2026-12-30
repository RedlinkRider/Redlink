//! Wall quads: the upper, middle and lower spans of every line side.

use glam::Vec3;
use redlink_resources::{LumpName, MapLinedef, MapSidedef, MapVertex};

use super::buffers::MeshBuffers;
use super::masked_order::MASKED_NUDGE;
use super::switches::{WallPart, switch_part};
use super::translucent::{BlendedQuad, SidePiece};
use super::{
    HeightLimit, MaskedEdge, PlaneKind, SceneError, SceneInputs, SceneMaterial,
    SceneMaterialKind, ScenePlane, ScenePlaneBatch, SceneVertex, SurfaceKind,
    SurfaceOwner, TextureAnchor, TextureScroll, VertexHeight, VertexLight,
    finite_f32, unlimited,
};

/// Linedef flag without which a line is a solid wall on both sides.
pub(super) const TWO_SIDED: u32 = 0x04;
/// Linedef flags that choose where wall textures start.
const UPPER_UNPEGGED: u32 = 0x08;
const LOWER_UNPEGGED: u32 = 0x10;

/// A linedef and what decides how its walls are drawn.
#[derive(Clone, Copy, Debug)]
pub(super) struct WallLine<'a> {
    pub(super) index: usize,
    pub(super) linedef: MapLinedef,
    /// Its ends as seen from the front.
    pub(super) ends: WallEnds,
    pub(super) front: WallSide<'a>,
    pub(super) back: WallSide<'a>,
}

/// How one side of a linedef is drawn, beyond its sidedef.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct WallSide<'a> {
    /// Where to find how far its textures have scrolled.
    pub(super) scroll_entry: Option<u32>,
    /// Overlapping middles in the plane of this side's masked middle that
    /// the original draws before it.
    pub(super) masked_steps: u32,
    /// The parts that a translucent middle is drawn in; empty for others.
    pub(super) translucent: &'a [SidePiece],
    /// The table of mixed colors of a translucent middle, if not the usual.
    pub(super) mixing_table: Option<LumpName>,
    /// Whether the opposite sector has an edge facing this side.
    pub(super) faced: bool,
}

/// A wall's ends as its viewer sees them.
///
/// A back side has the ends of its linedef swapped, so texture columns
/// always advance from `left`. This matches classic Doom, where no side is
/// drawn mirrored.
#[derive(Clone, Copy, Debug)]
pub(super) struct WallEnds {
    pub(super) left: MapVertex,
    pub(super) right: MapVertex,
}

impl WallEnds {
    const fn swapped(self) -> Self {
        Self { left: self.right, right: self.left }
    }

    fn coincide(self) -> bool {
        self.left.x == self.right.x && self.left.y == self.right.y
    }

    /// Scene X and Z of the left and the right end.
    fn in_scene(self) -> Result<[[f32; 2]; 2], SceneError> {
        let point = |end: MapVertex| {
            Ok([
                finite_f32("vertex X", end.x)?,
                -finite_f32("vertex Y", end.y)?,
            ])
        };
        Ok([point(self.left)?, point(self.right)?])
    }

    /// Classic wall contrast: walls along the map X axis are one light step
    /// darker and walls along the Y axis one step brighter.
    fn surface(self) -> SurfaceKind {
        if self.left.y == self.right.y {
            SurfaceKind::DarkWall
        } else if self.left.x == self.right.x {
            SurfaceKind::BrightWall
        } else {
            SurfaceKind::Wall
        }
    }
}

/// Appends the walls of both sides of a linedef. `switches` are the texture
/// pairs a press exchanges.
pub(super) fn append_line_walls(
    line: &WallLine<'_>,
    switches: &[[LumpName; 2]],
    inputs: &SceneInputs<'_>,
    mesh: &mut MeshBuffers,
) -> Result<Option<PendingSwitch>, SceneError> {
    let sidedef = |index: Option<usize>| {
        inputs
            .sidedefs
            .get(index?)
            .filter(|side| side.sector < inputs.sectors.len())
    };
    let front = sidedef(line.linedef.front);
    let back = sidedef(line.linedef.back);
    let ends = line.ends;
    let flags = line.linedef.flags;
    let mut builder = WallBuilder {
        mesh,
        inputs,
        line: line.index,
        // A press changes a texture of the line's front side only.
        switch_part: front.and_then(|side| {
            switch_part(side.upper, side.middle, side.lower, switches)
                .filter(|(_, other)| inputs.pictures.of_wall(*other).is_some())
        }),
        pending_switch: None,
        side: line.front,
    };
    match (front, back) {
        (Some(front), Some(back)) if flags & TWO_SIDED != 0 => {
            builder.append_side(ends, front, back.sector, flags)?;
            builder.switch_part = None;
            builder.side = line.back;
            builder.append_side(ends.swapped(), back, front.sector, flags)?;
        }
        // Without the flag the original knows no sector behind either side.
        // Source: `P_LoadSegs`.
        _ => {
            if let Some(front) = front {
                builder.append_middle(ends, front, flags)?;
            }
            if let Some(back) = back {
                builder.switch_part = None;
                builder.side = line.back;
                builder.append_middle(ends.swapped(), back, flags)?;
            }
        }
    }
    Ok(builder.pending_switch)
}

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
    pub(super) mesh: &'a mut MeshBuffers,
    pub(super) inputs: &'a SceneInputs<'a>,
    /// Linedef whose walls are being appended.
    pub(super) line: usize,
    /// Side being appended.
    pub(super) side: WallSide<'a>,
    /// Part of the side being appended that a switch press changes, with
    /// its replacement texture.
    pub(super) switch_part: Option<(WallPart, LumpName)>,
    pub(super) pending_switch: Option<PendingSwitch>,
}

impl WallBuilder<'_> {
    fn append_middle(
        &mut self,
        ends: WallEnds,
        side: &MapSidedef,
        flags: u32,
    ) -> Result<(), SceneError> {
        let Some(material) = side.middle else {
            return self.append_sky_above(ends, side, None);
        };
        self.texture(material)?;
        let sector = side.sector;
        let lower_unpegged = flags & LOWER_UNPEGGED != 0;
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
        self.append_span(ends, span, side, material)?;
        self.append_sky_above(ends, side, None)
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
        ends: WallEnds,
        side: &MapSidedef,
        opposite: Option<usize>,
    ) -> Result<(), SceneError> {
        let Some(sky) = self.inputs.sky else { return Ok(()) };
        let Some(top) = sky.top(side.sector) else { return Ok(()) };
        let from = match opposite.filter(|other| sky.top(*other).is_some()) {
            Some(other) => {
                let (Some(here), Some(there)) = (
                    self.inputs.sectors.get(side.sector),
                    self.inputs.sectors.get(other),
                ) else {
                    return Ok(());
                };
                let closed = there.floor_height >= here.ceiling_height
                    || there.ceiling_height <= here.floor_height;
                let lit_alike = self.inputs.lit_alike(
                    ScenePlane::ceiling(side.sector),
                    ScenePlane::ceiling(other),
                );
                if lit_alike && !closed {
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
        let texture = sky
            .own(ScenePlane::ceiling(side.sector))
            .map_or(sky.texture, |own| own.material.name);
        self.append_span(ends, span, side, texture)
    }

    /// Appends the lower, upper and masked middle of one side of a
    /// two-sided line.
    fn append_side(
        &mut self,
        ends: WallEnds,
        side: &MapSidedef,
        opposite: usize,
        flags: u32,
    ) -> Result<(), SceneError> {
        let span = lower_span(side, opposite, flags);
        if let Some(material) = side.lower {
            self.append_span(ends, span, side, material)?;
        } else {
            // QUIRK: a missing texture shows the neighbouring flat, as in
            // `R_RenderSegLoop`.
            self.append_flood(ends, span, ScenePlane::floor(opposite))?;
        }
        self.append_sky_above(ends, side, Some(opposite))?;
        // QUIRK: between two sky ceilings no upper texture is drawn, as in
        // `R_StoreWallRange`.
        let both_sky = self.inputs.sky.is_some_and(|sky| {
            sky.top(side.sector).is_some() && sky.top(opposite).is_some()
        });
        if !both_sky {
            let span = upper_span(side, opposite, flags);
            if let Some(material) = side.upper {
                self.append_span(ends, span, side, material)?;
            } else {
                // QUIRK: a missing texture shows the neighbouring flat, as in
                // `R_RenderSegLoop`.
                self.append_flood(ends, span, ScenePlane::ceiling(opposite))?;
            }
        }
        if let Some(material) = side.middle {
            self.append_masked(ends, side, opposite, flags, material)?;
        }
        Ok(())
    }

    fn texture(
        &self,
        name: LumpName,
    ) -> Result<&redlink_resources::IndexedImage, SceneError> {
        self.inputs
            .pictures
            .of_wall(name)
            .ok_or(SceneError::MissingWallTexture(name))
    }

    /// Projects `source`, a plane of the opposite sector, through a missing
    /// step span. The fragment shader intersects each camera ray with the
    /// plane, so the flat keeps its world projection and the gap is filled
    /// only from the plane's visible side.
    fn append_flood(
        &mut self,
        ends: WallEnds,
        span: WallSpan,
        source: ScenePlane,
    ) -> Result<(), SceneError> {
        let Some(sector) =
            self.inputs.sectors.get(source.sector).filter(|_| self.side.faced)
        else {
            return Ok(());
        };
        let Some(flat) = (match source.kind {
            PlaneKind::Floor => sector.floor_flat,
            PlaneKind::Ceiling => sector.ceiling_flat,
        }) else {
            return Ok(());
        };
        if source.kind == PlaneKind::Ceiling && flat.as_str() == super::SKY_FLAT
        {
            return Ok(());
        }
        let Some([bottom, top]) = self.span_heights(ends, span) else {
            return Ok(());
        };
        let [left, right] = ends.in_scene()?;
        let Some(material) = super::planes::changing_plane_material(
            flat,
            self.inputs.sky,
            self.inputs.own_sky(source),
            self.inputs.pictures,
        ) else {
            return Ok(());
        };
        let vertex = |[x, z]: [f32; 2], y, height| SceneVertex {
            position: Vec3::new(x, y, z),
            // The shader projects the flat, and adds its scrolling here.
            uv: [0.0; 2],
            height,
            texture_anchor: Some(TextureAnchor {
                plane: source,
                offset: 0.0,
                texture_height: 1.0,
            }),
            masked: None,
            light: VertexLight {
                sector: self.inputs.light_sector(source),
                colormap: self.inputs.colormap_row(source.sector),
                surface: SurfaceKind::Plane,
            },
            owner: SurfaceOwner::Line(self.line),
            scroll: self.inputs.plane_scroll(source),
        };
        let first_index = self.mesh.push_quad([
            vertex(left, bottom as f32, span.bottom),
            vertex(right, bottom as f32, span.bottom),
            vertex(right, top as f32, span.top),
            vertex(left, top as f32, span.top),
        ])?;
        if self.inputs.changing_planes.contains(&source) {
            let own_sky = self.inputs.transferred_sky(source.sector);
            let own_sky =
                own_sky.map(|sky| self.mesh.material_index(sky.material));
            self.mesh.plane_batches.push(ScenePlaneBatch {
                plane: source,
                batch: self.mesh.batches.len(),
                own_sky,
            });
        }
        let material = self.mesh.material_index(material);
        self.mesh.push_batch(material, first_index)
    }

    /// Initial bottom and top of a span, or `None` when it isn't drawn.
    ///
    /// A span with no height at load time is kept only when an adjacent
    /// sector can move; the renderer resolves its live height.
    fn span_heights(&self, ends: WallEnds, span: WallSpan) -> Option<[i32; 2]> {
        let bottom = self.vertex_height(span.bottom);
        let top = self.vertex_height(span.top);
        ((bottom < top || self.may_move(span)) && !ends.coincide())
            .then_some([bottom, top])
    }

    /// Initial map height of a plane.
    fn plane_height(&self, plane: ScenePlane) -> i32 {
        self.inputs.sectors.get(plane.sector).map_or(0, |sector| {
            match plane.kind {
                PlaneKind::Floor => sector.floor_height,
                PlaneKind::Ceiling => sector.ceiling_height,
            }
        })
    }

    fn vertex_height(&self, height: VertexHeight) -> i32 {
        let value = self.plane_height(height.plane);
        match height.limit {
            HeightLimit::None | HeightLimit::Past(_) => value,
            HeightLimit::AtMost(plane) => value.min(self.plane_height(plane)),
            HeightLimit::AtLeast(plane) => value.max(self.plane_height(plane)),
        }
    }

    fn may_move(&self, span: WallSpan) -> bool {
        [span.bottom, span.top].iter().any(|height| {
            let limit = match height.limit {
                HeightLimit::None => None,
                HeightLimit::AtMost(plane)
                | HeightLimit::AtLeast(plane)
                | HeightLimit::Past(plane) => Some(plane.sector),
            };
            self.inputs.moving.contains(&height.plane.sector)
                || limit
                    .is_some_and(|sector| self.inputs.moving.contains(&sector))
        })
    }

    /// Appends one wall quad, if it has any height or can get some.
    pub(super) fn append_span(
        &mut self,
        ends: WallEnds,
        span: WallSpan,
        side: &MapSidedef,
        material_name: LumpName,
    ) -> Result<(), SceneError> {
        let Some([bottom, top]) = self.span_heights(ends, span) else {
            return Ok(());
        };
        let texture = self.texture(material_name)?;
        let texture_height = f32::from(texture.height);
        let anchor_offset = span.anchor_offset
            + if span.anchor_above_texture {
                i32::from(texture.height)
            } else {
                0
            };
        let anchor = (self.plane_height(span.anchor) + anchor_offset) as f32;
        let [left, right] = ends.in_scene()?;
        let [u_left, u_right] =
            texture_columns(side, distance(left, right), texture.width);
        let light = VertexLight {
            sector: side.sector,
            colormap: self.inputs.colormap_row(side.sector),
            surface: if span.sky { SurfaceKind::Sky } else { ends.surface() },
        };
        let ceiling = ScenePlane::ceiling(side.sector);
        let own_sky =
            self.inputs.own_sky(ceiling).filter(|_| span.sky).copied();
        let scroll = own_sky
            .map_or_else(|| self.scroll(texture.width), |sky| sky.scroll);
        let vertex = |[x, z]: [f32; 2], y: f32, u, height| SceneVertex {
            position: Vec3::new(x, y, z),
            uv: own_sky
                .map_or([u, (anchor - y) / texture_height], |sky| sky.offsets),
            height,
            texture_anchor: Some(TextureAnchor {
                plane: span.anchor,
                offset: anchor_offset as f32,
                texture_height,
            }),
            masked: None,
            light,
            owner: SurfaceOwner::Line(self.line),
            scroll,
        };
        self.push_wall(
            [
                vertex(left, bottom as f32, u_left, span.bottom),
                vertex(right, bottom as f32, u_right, span.bottom),
                vertex(right, top as f32, u_right, span.top),
                vertex(left, top as f32, u_left, span.top),
            ],
            material_name,
            // The sky replaces the upper texture, so no switch shows there.
            (!span.sky).then_some(span.part),
            own_sky.map_or(SceneMaterialKind::Wall, |sky| sky.material.kind),
        )?;
        Ok(())
    }

    /// Appends the masked middle texture of one side of a two-sided line.
    ///
    /// Classic Doom draws it once, without vertical tiling, hanging from
    /// the lower ceiling or, on a lower-unpegged line, standing on the
    /// higher floor, clipped to the opening. Transparent texels are
    /// discarded by the renderer. An opening closed at load time gets no
    /// texture unless one of the sectors can move.
    fn append_masked(
        &mut self,
        ends: WallEnds,
        side: &MapSidedef,
        opposite: usize,
        flags: u32,
        material_name: LumpName,
    ) -> Result<(), SceneError> {
        if ends.coincide() {
            return Ok(());
        }
        let texture = self.texture(material_name)?;
        let texture_height = f32::from(texture.height);
        let on_floor = flags & LOWER_UNPEGGED != 0;
        let top_edge =
            self.masked_top_edge(side, opposite, on_floor, texture_height);
        let bottom_edge = MaskedEdge { bottom: true, ..top_edge };
        let (Some((bottom, top_of_texture)), Some((top, _))) =
            (self.initial_edge(bottom_edge), self.initial_edge(top_edge))
        else {
            return Ok(());
        };
        let may_move = [side.sector, opposite]
            .iter()
            .any(|sector| self.inputs.moving.contains(sector));
        if bottom >= top && !may_move {
            return Ok(());
        }
        let [left, right] = ends.in_scene()?;
        let length = distance(left, right);
        let [u_left, u_right] = texture_columns(side, length, texture.width);
        // Toward the viewer, so the middle the original draws last wins.
        let nudge = self.side.masked_steps as f32 * MASKED_NUDGE / length;
        let ([x1, z1], [x2, z2]) = (left, right);
        let (nudge_x, nudge_z) = ((z1 - z2) * nudge, (x2 - x1) * nudge);
        let scroll = self.scroll(texture.width);
        let pieces = self.side.translucent;
        let is_switch =
            self.switch_part.is_some_and(|(part, _)| part == WallPart::Middle);
        let (owner, mut blended) = (SurfaceOwner::Line(self.line), Vec::new());
        let colormap = self.inputs.colormap_row(side.sector);
        let vertex = |[x, z]: [f32; 2], y: f32, u, edge| SceneVertex {
            position: Vec3::new(x + nudge_x, y, z + nudge_z),
            uv: [u, (top_of_texture - y) / texture_height],
            // Unused: the masked edge decides the height.
            height: unlimited(ScenePlane::floor(side.sector)),
            texture_anchor: None,
            masked: Some(edge),
            light: VertexLight {
                sector: side.sector,
                colormap,
                surface: ends.surface(),
            },
            owner,
            scroll,
        };
        let table = self.side.mixing_table;
        let kind = SceneMaterialKind::TranslucentWall { table };
        let mut push = |ends: [f32; 2], kind| {
            // Exact at both ends, and the same where two pieces meet.
            let between = |a: f32, b: f32, share| a * (1.0 - share) + b * share;
            let [(left, u_left), (right, u_right)] = ends.map(|share| {
                let end = [between(x1, x2, share), between(z1, z2, share)];
                (end, between(u_left, u_right, share))
            });
            self.push_wall(
                [
                    vertex(left, bottom, u_left, bottom_edge),
                    vertex(right, bottom, u_right, bottom_edge),
                    vertex(right, top, u_right, top_edge),
                    vertex(left, top, u_left, top_edge),
                ],
                material_name,
                Some(WallPart::Middle),
                kind,
            )
        };
        let Some(first) = pieces.first() else {
            push([0.0, 1.0], SceneMaterialKind::MaskedWall)?;
            return Ok(());
        };
        // A press changes one quad, so a switch stays whole.
        let whole = [SidePiece::whole(first.leaf)];
        for &piece in if is_switch { &whole } else { pieces } {
            let ends = piece.ends.map(|share| share as f32);
            let first_index = push(ends, kind)?;
            blended.push(BlendedQuad { piece, first_index });
        }
        self.mesh.blended.extend(blended);
        Ok(())
    }

    fn masked_top_edge(
        &self,
        side: &MapSidedef,
        opposite: usize,
        on_floor: bool,
        texture_height: f32,
    ) -> MaskedEdge {
        let sectors = &self.inputs.sectors;
        let (same_floor, same_ceiling) =
            match (sectors.get(side.sector), sectors.get(opposite)) {
                (Some(a), Some(b)) => {
                    let lit_alike = |plane: fn(usize) -> ScenePlane| {
                        self.inputs
                            .lit_alike(plane(side.sector), plane(opposite))
                    };
                    (
                        a.floor_flat == b.floor_flat
                            && lit_alike(ScenePlane::floor),
                        a.ceiling_flat == b.ceiling_flat
                            && lit_alike(ScenePlane::ceiling),
                    )
                }
                _ => (false, false),
            };
        MaskedEdge {
            same_floor,
            same_ceiling,
            lower_texture: side.lower.is_some(),
            upper_texture: side.upper.is_some(),
            sky_ceiling: self
                .inputs
                .sky
                .is_some_and(|sky| sky.top(side.sector).is_some()),
            sectors: [side.sector, opposite],
            on_floor,
            top_offset: side.y_offset as f32
                + if on_floor { texture_height } else { 0.0 },
            texture_height,
            bottom: false,
        }
    }

    /// Height of a masked edge, and of its texture's top, as the map starts.
    fn initial_edge(&self, edge: MaskedEdge) -> Option<(f32, f32)> {
        let height = |sector: usize, kind| {
            self.inputs.sectors.get(sector)?;
            Some(self.plane_height(ScenePlane { sector, kind }) as f32)
        };
        edge.resolve_with(height, None)
    }

    const fn scroll(&self, texture_width: u16) -> TextureScroll {
        TextureScroll { entry: self.side.scroll_entry, texture_width }
    }

    /// Appends a quad given as bottom-left, bottom-right, top-right and
    /// top-left corners. `part` is the side texture it shows, if any; the
    /// quad of the side's switch part becomes the line's switch surface.
    /// `kind` says whether transparent texels are cut out. Returns the quad's
    /// first index. A translucent quad gets a batch of its own.
    fn push_wall(
        &mut self,
        corners: [SceneVertex; 4],
        material_name: LumpName,
        part: Option<WallPart>,
        kind: SceneMaterialKind,
    ) -> Result<u32, SceneError> {
        let first_index = self.mesh.push_quad(corners)?;
        if let Some((switch_part, other)) = self.switch_part
            && part == Some(switch_part)
        {
            self.pending_switch = Some(PendingSwitch {
                first_index,
                toggled_material: self
                    .mesh
                    .material_index(SceneMaterial { name: other, kind }),
            });
        }
        let material = self
            .mesh
            .material_index(SceneMaterial { name: material_name, kind });
        if matches!(kind, SceneMaterialKind::TranslucentWall { .. }) {
            self.mesh.push_batch(material, first_index)?;
        } else {
            self.mesh.extend_batch(material, first_index)?;
        }
        Ok(first_index)
    }
}

/// The step up to the opposite floor.
///
/// Like [`upper_span`] it runs between this side's plane and the opposite
/// sector's, limited so it collapses instead of inverting when the opposite
/// plane passes this one.
fn lower_span(side: &MapSidedef, opposite: usize, flags: u32) -> WallSpan {
    let own_floor = ScenePlane::floor(side.sector);
    let opposite_floor = ScenePlane::floor(opposite);
    WallSpan {
        bottom: unlimited(own_floor),
        top: VertexHeight {
            plane: opposite_floor,
            limit: HeightLimit::AtLeast(own_floor),
        },
        anchor: if flags & LOWER_UNPEGGED != 0 {
            ScenePlane::ceiling(side.sector)
        } else {
            opposite_floor
        },
        anchor_offset: side.y_offset,
        anchor_above_texture: false,
        sky: false,
        part: WallPart::Bottom,
    }
}

/// The step down to the opposite ceiling.
fn upper_span(side: &MapSidedef, opposite: usize, flags: u32) -> WallSpan {
    let own_ceiling = ScenePlane::ceiling(side.sector);
    let opposite_ceiling = ScenePlane::ceiling(opposite);
    let unpegged = flags & UPPER_UNPEGGED != 0;
    WallSpan {
        bottom: VertexHeight {
            plane: opposite_ceiling,
            limit: HeightLimit::AtMost(own_ceiling),
        },
        top: unlimited(own_ceiling),
        anchor: if unpegged { own_ceiling } else { opposite_ceiling },
        anchor_offset: side.y_offset,
        anchor_above_texture: !unpegged,
        sky: false,
        part: WallPart::Top,
    }
}

fn distance([x1, z1]: [f32; 2], [x2, z2]: [f32; 2]) -> f32 {
    ((x2 - x1).powi(2) + (z2 - z1).powi(2)).sqrt()
}

/// Texture coordinates of a wall's left and right end.
fn texture_columns(
    side: &MapSidedef,
    length: f32,
    texture_width: u16,
) -> [f32; 2] {
    let offset = side.x_offset as f32;
    [offset, offset + length].map(|column| column / f32::from(texture_width))
}
