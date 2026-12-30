//! Decoded resources and the CPU scene in the renderer's upload format: the
//! textures, palettes and light rows a scene draws with, and their upload.

use std::collections::BTreeMap;

use redlink_resources::{
    ColormapSet, FlatCatalog, IndexedImage, Namespace, Palette, PaletteSet,
    ResourceStore, SkyDefinition, SkyKind, SkyLayer, Translucency,
    WallTextureCatalog,
};

use crate::mesh::{
    HeightLimit, MapScene, Pictures, PlaneKind, SceneError, SceneMaterial,
    SceneMaterialKind, ScenePlane, SceneVertex,
};
use crate::{
    HeightLimit as RenderHeightLimit, LIGHT_ROWS,
    MaskedEdge as RenderMaskedEdge, PALETTE_SIZE, RenderError, Renderer,
    SceneColormap, SceneMaterial as RenderSceneMaterial, SceneUpload,
    SceneVertex as RenderSceneVertex, SkyFront, SkyProjection, SkySource,
    TextureAnchor as RenderTextureAnchor,
};

/// A material as the renderer takes it: a palette index and a coverage
/// byte per texel, and the true colors of a picture that has any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MaterialTexels {
    /// Material width in texels.
    pub width: u16,
    /// Material height in texels.
    pub height: u16,
    /// Row-major palette index and coverage byte pairs.
    pub texels: Vec<u8>,
    /// As in [`SceneMaterial::colors`](crate::SceneMaterial::colors).
    pub colors: Option<Vec<[u8; 4]>>,
}

impl MaterialTexels {
    /// Width and height in texels.
    #[must_use]
    pub fn size(&self) -> [u32; 2] {
        [self.width, self.height].map(u32::from)
    }

    /// Interleaves an indexed image's pixels and coverage into renderer texels.
    /// Supply one index and one coverage byte per pixel. Only paired bytes
    /// are copied. The renderer validates the resulting size on upload.
    ///
    /// ```
    /// use redlink_render::MaterialTexels;
    /// use redlink_resources::IndexedImage;
    ///
    /// let image = IndexedImage {
    ///     width: 2, height: 1, left_offset: 0, top_offset: 0,
    ///     pixels: vec![1, 2], coverage: vec![255, 0], colors: None,
    /// };
    /// let material = MaterialTexels::from_image(&image);
    /// assert_eq!(material.texels, [1, 255, 2, 0]);
    /// ```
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
            colors: image.colors.clone(),
        }
    }
}

/// One PLAYPAL palette's colours, plain and under every colormap row.
///
/// ```no_run
/// use redlink_render::{ViewPalette, lit_palette, plain_palette};
/// use redlink_resources::ResourceStore;
///
/// let (store, _) = ResourceStore::mount_iwad("DOOM1.WAD")?;
/// let (palettes, palette) = store.decode_game_palettes()?;
/// let colormaps = store.decode_game_colormaps()?;
/// let views = ViewPalette::all(&palettes, &colormaps);
/// assert_eq!(views.len(), 14); // Red, gold and green follow the plain one.
///
/// // One palette by itself.
/// assert_eq!(views[0].plain, plain_palette(&palette));
/// assert_eq!(views[0].lit, lit_palette(&palette, &colormaps));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewPalette {
    /// Plain 256-colour RGBA8 palette.
    pub plain: Vec<u8>,
    /// RGBA8 colours for each palette index under each colormap row.
    pub lit: Vec<u8>,
}

impl ViewPalette {
    /// Every palette of `palettes`, plain and lit by `colormaps`.
    /// See the [example](Self).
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

    /// These colors, followed by the rows of `level` that are not the game's:
    /// the colormaps of sectors, which replace that of the view.
    #[must_use]
    pub fn with_sector_colormaps(&self, level: &Self) -> Self {
        let sectors = level.lit.get(self.lit.len()..).unwrap_or_default();
        Self { plain: self.plain.clone(), lit: [&self.lit, sectors].concat() }
    }
}

/// A palette's 256 colours as RGBA8. See the [example](ViewPalette).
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
/// See the [example](ViewPalette).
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

/// How a WAD wants a texture to look where it is the sky. See the
/// [example](crate::mesh::MapScene).
#[derive(Clone, Debug, PartialEq)]
pub struct MaterialSky {
    /// How it is laid on the sky.
    pub layer: SkyLayer,
    /// The sky in front of it, and how that is laid.
    pub front: Option<(SkyLayer, MaterialTexels)>,
}

/// Renderer inputs decoded from resources for one scene.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneAssets {
    /// The texels of every scene material, in `MapScene::materials` order.
    pub materials: Vec<MaterialTexels>,
    /// The high-resolution pictures of those that have one, to be drawn at
    /// the size of the ordinary ones.
    pub high_resolution: Vec<Option<MaterialTexels>>,
    /// How every translucent one of them mixes with what lies behind it.
    pub translucency: Vec<Option<Translucency>>,
    /// How those of them look in the sky that a WAD defines as one.
    pub skies: Vec<Option<MaterialSky>>,
    /// Row-major RGBA8 lit palette, 256 texels per colormap row.
    pub colormap: Vec<u8>,
    /// Number of rows in the lit colormap.
    pub colormap_rows: u32,
    /// Every PLAYPAL palette, for the red, gold and green view palettes.
    pub view_palettes: Vec<ViewPalette>,
}

/// The decoded resources a scene's assets come from.
#[derive(Clone, Copy, Debug)]
pub struct SceneSources<'a> {
    /// Wall textures used to resolve scene materials.
    pub textures: &'a WallTextureCatalog,
    /// Flat images used to resolve scene materials.
    pub flats: &'a FlatCatalog,
    /// The palette the game draws with.
    pub palette: &'a Palette,
    /// Available PLAYPAL palettes for view palette changes.
    pub palettes: &'a PaletteSet,
    /// Colormap rows used to build the lit palettes.
    pub colormaps: &'a ColormapSet,
    /// Where to find the tables that say how translucent walls mix.
    pub resources: &'a ResourceStore,
}

/// Most rows of the colormap table: every device has textures of this height.
const MAX_COLORMAP_ROWS: u32 = 2048;

impl SceneAssets {
    /// Adds the light rows of `colormap` after those there are, for sectors
    /// that are drawn in it, and returns its first row. `None` if there is no
    /// room. The palettes are those the assets were decoded with.
    pub fn add_colormap(
        &mut self,
        colormap: &ColormapSet,
        palette: &Palette,
        palettes: &PaletteSet,
    ) -> Option<u32> {
        let first = self.colormap_rows;
        let rows = first + LIGHT_ROWS;
        if rows > MAX_COLORMAP_ROWS {
            return None;
        }
        let bytes = (PALETTE_SIZE * LIGHT_ROWS * 4) as usize;
        let lit = |palette| {
            let mut lit = lit_palette(palette, colormap);
            lit.resize(bytes, 0);
            lit
        };
        self.colormap.extend(lit(palette));
        for (view, palette) in
            self.view_palettes.iter_mut().zip(palettes.palettes())
        {
            view.lit.extend(lit(palette));
        }
        self.colormap_rows = rows;
        Some(first)
    }

    /// Gathers the texels of every material `scene` uses and the palette and
    /// light rows it draws with. See the [example](crate::mesh::MapScene).
    ///
    /// # Errors
    ///
    /// Returns [`SceneError::MissingWallTexture`] or
    /// [`SceneError::MissingFlat`] for a material the sources lack, as when
    /// they are not the ones the scene was built from.
    pub fn decode(
        scene: &MapScene,
        sources: SceneSources<'_>,
    ) -> Result<Self, SceneError> {
        let pictures =
            Pictures { textures: sources.textures, flats: sources.flats };
        let materials = scene
            .materials
            .iter()
            .map(|material| {
                match material.kind {
                    SceneMaterialKind::Wall
                    | SceneMaterialKind::MaskedWall
                    | SceneMaterialKind::TranslucentWall { .. }
                    | SceneMaterialKind::Sky
                    | SceneMaterialKind::TransferredSky { .. } => pictures
                        .of_wall(material.name)
                        .ok_or(SceneError::MissingWallTexture(material.name)),
                    SceneMaterialKind::Flat => pictures
                        .of_plane(material.name)
                        .ok_or(SceneError::MissingFlat(material.name)),
                }
                .map(MaterialTexels::from_image)
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            materials,
            high_resolution: high_resolution(scene, sources),
            translucency: material_translucency(scene, sources),
            skies: material_skies(scene, sources),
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
    /// sector lights. No texture has scrolled yet.
    ///
    /// Later frames send only what changed, with tables of the same lengths:
    /// See the [example](crate).
    ///
    /// ```no_run
    /// use redlink_render::mesh::TextureShift;
    /// use redlink_render::{CameraPose, RenderError, Renderer};
    ///
    /// /// What moves in a level.
    /// struct Moment<'a> {
    ///     heights: &'a [f32],
    ///     lights: &'a [i32],
    ///     scrolls: &'a [TextureShift],
    ///     materials: &'a [usize],
    ///     camera: CameraPose,
    ///     level_tics: u32,
    /// }
    ///
    /// fn next_frame(renderer: &mut Renderer<'_>, now: &Moment<'_>) -> Result<(), RenderError> {
    ///     renderer.set_plane_heights(now.heights)?;
    ///     renderer.set_sector_lights(now.lights)?;
    ///     renderer.set_texture_scrolls(now.scrolls)?;
    ///     renderer.set_batch_materials(now.materials)?;
    ///     renderer.set_camera_pose(now.camera, now.level_tics)?;
    ///     renderer.draw(|| {})?;
    ///     Ok(())
    /// }
    ///
    /// fn leave_level(renderer: &mut Renderer<'_>) {
    ///     renderer.clear_scene();
    /// }
    /// ```
    ///
    /// # Errors
    ///
    /// Fails as [`Self::set_scene`] does.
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
        let maximum = self.max_texture_dimension_2d();
        let materials: Vec<_> = assets
            .materials
            .iter()
            .zip(&assets.high_resolution)
            .zip(&scene.materials)
            .zip(&assets.translucency)
            .zip(&assets.skies)
            .map(|(((pictures, descriptor), &translucency), sky)| {
                let (ordinary, detailed) = pictures;
                let picture = detailed
                    .as_ref()
                    .filter(|it| u32::from(it.width.max(it.height)) <= maximum)
                    .unwrap_or(ordinary);
                RenderSceneMaterial {
                    width: u32::from(picture.width),
                    height: u32::from(picture.height),
                    texels: &picture.texels,
                    colors: picture.colors.as_deref(),
                    drawn_size: Some(ordinary.size()),
                    sky_projection: SkyProjection {
                        source: match descriptor.kind {
                            SceneMaterialKind::Sky => SkySource::Map,
                            SceneMaterialKind::TransferredSky { mirrored } => {
                                SkySource::Transferred { mirrored }
                            }
                            _ => SkySource::None,
                        },
                        layer: sky.as_ref().map(|sky| sky.layer),
                        front: sky.as_ref().and_then(sky_front),
                    },
                    cut_out: matches!(
                        descriptor.kind,
                        SceneMaterialKind::MaskedWall
                            | SceneMaterialKind::TranslucentWall { .. }
                    ),
                    translucency,
                }
            })
            .collect();
        self.set_scene_with_steps(
            SceneUpload {
                vertices: &vertices,
                indices: &scene.indices,
                materials: &materials,
                batches: &scene.batches,
                clusters: &scene.clusters,
                blend_order: &scene.blend_order,
                plane_heights,
                sector_lights,
                scroll_count: scene.scroll_count(),
                colormap: SceneColormap {
                    rows: assets.colormap_rows,
                    pixels: &assets.colormap,
                },
            },
            &scene.step_edges,
        )
    }
}

fn sky_front(sky: &MaterialSky) -> Option<SkyFront<'_>> {
    let (layer, image) = sky.front.as_ref()?;
    Some(SkyFront {
        layer: *layer,
        width: u32::from(image.width),
        height: u32::from(image.height),
        texels: &image.texels,
    })
}

/// The high-resolution picture that takes the place of each material of
/// `scene`, if a WAD brings one.
fn high_resolution(
    scene: &MapScene,
    sources: SceneSources<'_>,
) -> Vec<Option<MaterialTexels>> {
    let SceneSources { textures, resources, palette, .. } = sources;
    let materials = scene.materials.iter().map(|material| {
        let name = material.name;
        let texture = textures.source(name);
        let flat = resources.find(Namespace::Flats, name).map(|id| id.mount());
        let source = match material.kind {
            SceneMaterialKind::Flat => flat.or(texture),
            _ => texture.or(flat),
        };
        let image = resources.decode_high_resolution(name, source?, palette)?;
        Some(MaterialTexels::from_image(&image))
    });
    materials.collect()
}

/// How a WAD lays each wall texture of `scene` that it defines as a sky. An
/// animated sky keeps its place: frames without a definition of their own
/// lie as the first one with it does.
fn material_skies(
    scene: &MapScene,
    sources: SceneSources<'_>,
) -> Vec<Option<MaterialSky>> {
    let skies = sources.resources.sky_definitions();
    let front = |sky: &SkyDefinition| {
        let SkyKind::Foreground(layer) = sky.kind else { return None };
        let image = sources.textures.get(layer.texture)?;
        Some((layer, MaterialTexels::from_image(image)))
    };
    let look = |material: &SceneMaterial| {
        let is_wall = !matches!(material.kind, SceneMaterialKind::Flat);
        let sky = skies.sky(material.name).filter(|_| is_wall)?;
        Some(MaterialSky { layer: sky.back, front: front(sky) })
    };
    let mut looks: Vec<_> = scene.materials.iter().map(look).collect();
    for animation in &scene.animations {
        let mut frames = animation.frames.iter();
        let shared = frames.find_map(|&frame| looks.get(frame)?.clone());
        for &frame in &animation.frames {
            if let Some(look @ None) = looks.get_mut(frame) {
                look.clone_from(&shared);
            }
        }
    }
    looks
}

/// The shares of every material of `scene`, `None` for solid ones. A table
/// that cannot be used counts as the usual one.
fn material_translucency(
    scene: &MapScene,
    sources: SceneSources<'_>,
) -> Vec<Option<Translucency>> {
    let SceneSources { resources, palette, .. } = sources;
    let mut measured = BTreeMap::new();
    let materials = scene.materials.iter();
    let shares = materials.map(|material| {
        let SceneMaterialKind::TranslucentWall { table } = material.kind else {
            return None;
        };
        Some(*measured.entry(table).or_insert_with(|| {
            table
                .and_then(|name| resources.translucency(name, palette))
                .unwrap_or_else(|| resources.default_translucency(palette))
        }))
    });
    shares.collect()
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
        colormap: vertex
            .light
            .colormap
            .map(u32::try_from)
            .transpose()
            .map_err(|_| RenderError::TooManyScenePlanes)?,
        surface: vertex.light.surface,
        surface_id: vertex.owner.id(),
        scroll: vertex.scroll,
    })
}

#[cfg(test)]
mod tests;
