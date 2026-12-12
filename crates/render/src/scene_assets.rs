//! Decoded resources and the CPU scene in the renderer's upload format: the
//! textures, palettes and light rows a scene draws with, and their upload.

use redlink_resources::{
    ColormapSet, FlatCatalog, IndexedImage, Palette, PaletteSet,
    WallTextureCatalog,
};

use crate::mesh::{
    HeightLimit, MapScene, PlaneKind, SceneError, SceneMaterialKind,
    ScenePlane, SceneVertex, SurfaceKind,
};
use crate::{
    HeightLimit as RenderHeightLimit, MaskedEdge as RenderMaskedEdge,
    RenderError, Renderer, SceneBatch as RenderSceneBatch,
    SceneCluster as RenderSceneCluster, SceneColormap,
    SceneMaterial as RenderSceneMaterial, SceneUpload,
    SceneVertex as RenderSceneVertex, SurfaceKind as RenderSurfaceKind,
    TextureAnchor as RenderTextureAnchor,
};

/// A material as the renderer takes it: a palette index and a coverage
/// byte per texel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MaterialTexels {
    pub width: u16,
    pub height: u16,
    pub texels: Vec<u8>,
}

impl MaterialTexels {
    #[must_use]
    pub fn from_image(image: &IndexedImage) -> Self {
        Self {
            width: image.width,
            height: image.height,
            texels: image
                .pixels
                .iter()
                .zip(&image.coverage)
                .flat_map(|(index, coverage)| [*index, *coverage])
                .collect(),
        }
    }
}

/// One PLAYPAL palette's colours, plain and under every colormap row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewPalette {
    pub plain: Vec<u8>,
    pub lit: Vec<u8>,
}

impl ViewPalette {
    /// Every palette of `palettes`, plain and lit by `colormaps`.
    #[must_use]
    pub fn all(palettes: &PaletteSet, colormaps: &ColormapSet) -> Vec<Self> {
        palettes
            .palettes()
            .iter()
            .map(|palette| Self {
                plain: plain_palette(palette),
                lit: lit_palette(palette, colormaps),
            })
            .collect()
    }
}

/// A palette's 256 colours as RGBA8.
#[must_use]
pub fn plain_palette(palette: &Palette) -> Vec<u8> {
    (0..=u8::MAX)
        .flat_map(|index| {
            let [red, green, blue] = palette.color(index);
            [red, green, blue, 255]
        })
        .collect()
}

/// Colours every palette index takes under every colormap, as RGBA8 rows.
#[must_use]
pub fn lit_palette(palette: &Palette, colormaps: &ColormapSet) -> Vec<u8> {
    colormaps
        .maps()
        .iter()
        .flatten()
        .flat_map(|index| {
            let [red, green, blue] = palette.color(*index);
            [red, green, blue, 255]
        })
        .collect()
}

/// Renderer inputs decoded from resources for one scene.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneAssets {
    /// The texels of every scene material, in `MapScene::materials` order.
    pub materials: Vec<MaterialTexels>,
    /// Row-major RGBA8 lit palette, 256 texels per colormap row.
    pub colormap: Vec<u8>,
    pub colormap_rows: u32,
    /// Every PLAYPAL palette, for the red, gold and green view palettes.
    pub view_palettes: Vec<ViewPalette>,
}

/// The decoded resources a scene's assets come from.
#[derive(Clone, Copy)]
pub struct SceneSources<'a> {
    pub textures: &'a WallTextureCatalog,
    pub flats: &'a FlatCatalog,
    /// The palette the game draws with.
    pub palette: &'a Palette,
    pub palettes: &'a PaletteSet,
    pub colormaps: &'a ColormapSet,
}

impl SceneAssets {
    /// Gathers the texels of every material `scene` uses and the palette
    /// and light rows it draws with.
    pub fn decode(
        scene: &MapScene,
        sources: SceneSources<'_>,
    ) -> Result<Self, SceneError> {
        let materials = scene
            .materials
            .iter()
            .map(|material| {
                match material.kind {
                    SceneMaterialKind::Wall
                    | SceneMaterialKind::MaskedWall
                    | SceneMaterialKind::Sky => sources
                        .textures
                        .get(material.name)
                        .ok_or(SceneError::MissingWallTexture(material.name)),
                    SceneMaterialKind::Flat => sources
                        .flats
                        .get(material.name)
                        .ok_or(SceneError::MissingFlat(material.name)),
                }
                .map(MaterialTexels::from_image)
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            materials,
            colormap_rows: u32::try_from(sources.colormaps.maps().len())
                .map_err(|_| SceneError::TooManyColormaps)?,
            colormap: lit_palette(sources.palette, sources.colormaps),
            view_palettes: ViewPalette::all(
                sources.palettes,
                sources.colormaps,
            ),
        })
    }
}

impl Renderer<'_> {
    /// Uploads `scene` and its assets with the current plane heights and
    /// sector lights.
    pub fn upload_map_scene(
        &mut self,
        scene: &MapScene,
        assets: &SceneAssets,
        plane_heights: &[f32],
        sector_lights: &[i32],
    ) -> Result<(), RenderError> {
        let vertices = scene
            .vertices
            .iter()
            .map(render_vertex)
            .collect::<Result<Vec<_>, _>>()?;
        let materials: Vec<_> = assets
            .materials
            .iter()
            .zip(&scene.materials)
            .map(|(material, descriptor)| RenderSceneMaterial {
                width: u32::from(material.width),
                height: u32::from(material.height),
                texels: &material.texels,
                sky_projection: descriptor.kind == SceneMaterialKind::Sky,
                cut_out: descriptor.kind == SceneMaterialKind::MaskedWall,
            })
            .collect();
        let batches: Vec<_> = scene
            .batches
            .iter()
            .map(|batch| RenderSceneBatch {
                material: batch.material,
                first_index: batch.first_index,
                index_count: batch.index_count,
            })
            .collect();
        let clusters: Vec<_> = scene
            .clusters
            .iter()
            .map(|cluster| RenderSceneCluster {
                batch: cluster.batch,
                first_index: cluster.first_index,
                index_count: cluster.index_count,
                min: cluster.min,
                max: cluster.max,
            })
            .collect();
        self.set_scene(SceneUpload {
            vertices: &vertices,
            indices: &scene.indices,
            materials: &materials,
            batches: &batches,
            clusters: &clusters,
            plane_heights,
            sector_lights,
            colormap: SceneColormap {
                rows: assets.colormap_rows,
                pixels: &assets.colormap,
            },
        })
    }
}

fn render_plane(plane: ScenePlane) -> Result<u32, RenderError> {
    u32::try_from(plane.height_index())
        .map_err(|_| RenderError::TooManyScenePlanes)
}

fn render_vertex(
    vertex: &SceneVertex,
) -> Result<RenderSceneVertex, RenderError> {
    Ok(RenderSceneVertex {
        position: vertex.position.to_array(),
        uv: vertex.uv,
        height_plane: render_plane(vertex.height.plane)?,
        height_limit: match vertex.height.limit {
            HeightLimit::None => RenderHeightLimit::None,
            HeightLimit::AtMost(plane) => {
                RenderHeightLimit::AtMost(render_plane(plane)?)
            }
            HeightLimit::AtLeast(plane) => {
                RenderHeightLimit::AtLeast(render_plane(plane)?)
            }
            HeightLimit::Past(plane) => {
                RenderHeightLimit::Past(render_plane(plane)?)
            }
        },
        texture_anchor: vertex
            .texture_anchor
            .map(|anchor| {
                Ok::<_, RenderError>(RenderTextureAnchor {
                    plane: render_plane(anchor.plane)?,
                    offset: anchor.offset,
                    texture_height: anchor.texture_height,
                })
            })
            .transpose()?,
        masked: vertex
            .masked
            .map(|edge| {
                let floor = |sector| {
                    render_plane(ScenePlane { sector, kind: PlaneKind::Floor })
                };
                Ok::<_, RenderError>(RenderMaskedEdge {
                    floors: [floor(edge.sectors[0])?, floor(edge.sectors[1])?],
                    on_floor: edge.on_floor,
                    top_offset: edge.top_offset,
                    texture_height: edge.texture_height,
                    bottom: edge.bottom,
                    same_floor: edge.same_floor,
                    same_ceiling: edge.same_ceiling,
                    lower_texture: edge.lower_texture,
                    upper_texture: edge.upper_texture,
                    sky_ceiling: edge.sky_ceiling,
                })
            })
            .transpose()?,
        light_sector: u32::try_from(vertex.light.sector)
            .map_err(|_| RenderError::TooManyScenePlanes)?,
        surface: match vertex.light.surface {
            SurfaceKind::Wall => RenderSurfaceKind::Wall,
            SurfaceKind::DarkWall => RenderSurfaceKind::DarkWall,
            SurfaceKind::BrightWall => RenderSurfaceKind::BrightWall,
            SurfaceKind::Plane => RenderSurfaceKind::Plane,
            SurfaceKind::Sky => RenderSurfaceKind::Sky,
        },
        surface_id: vertex.owner.id(),
        wall_scroll: vertex.wall_scroll,
    })
}

#[cfg(test)]
mod tests;
