//! Errors the renderer reports.

use thiserror::Error;

#[derive(Debug, Error)]
/// Failure during renderer setup, upload, drawing or readback.
pub enum RenderError {
    /// The native window could not be connected to wgpu.
    #[error("could not create the GPU presentation surface: {0}")]
    CreateSurface(#[from] wgpu::CreateSurfaceError),
    /// No graphics adapter can present to the selected surface.
    #[error(
        "could not find a graphics adapter for the presentation surface: {0}"
    )]
    RequestAdapter(#[from] wgpu::RequestAdapterError),
    /// The graphics adapter could not create a logical device.
    #[error("could not create the GPU device: {0}")]
    RequestDevice(#[from] wgpu::RequestDeviceError),
    /// The adapter and surface have no mutually supported configuration.
    #[error("the graphics adapter does not support the presentation surface")]
    UnsupportedSurface,
    /// wgpu rejected presentation because renderer state is invalid.
    #[error("wgpu rejected the presentation surface state")]
    SurfaceValidation,
    /// An uploaded image has a zero width or height.
    #[error("render images must have non-zero dimensions")]
    EmptyImage,
    /// RGBA data does not contain exactly four bytes for every pixel.
    #[error(
        "image data has {actual} bytes; {expected} required for {width}×{height} pixels"
    )]
    InvalidImageData {
        /// Image width in pixels.
        width: u32,
        /// Image height in pixels.
        height: u32,
        /// Required byte length.
        expected: usize,
        /// Supplied byte length.
        actual: usize,
    },
    /// Image dimensions overflow the addressable RGBA byte length.
    #[error("RGBA image dimensions {width}×{height} are too large")]
    ImageTooLarge {
        /// Image width in pixels.
        width: u32,
        /// Image height in pixels.
        height: u32,
    },
    /// Image dimensions exceed the GPU's two-dimensional texture limit.
    #[error(
        "RGBA image dimensions {width}×{height} exceed the GPU limit of {maximum} pixels per side"
    )]
    ImageExceedsDeviceLimit {
        /// Image width in pixels.
        width: u32,
        /// Image height in pixels.
        height: u32,
        /// Maximum supported width or height.
        maximum: u32,
    },
    /// A scene has no drawable triangles.
    #[error("scene must contain vertices and triangle indices")]
    EmptyScene,
    /// A scene index does not reference an uploaded vertex.
    #[error("scene index {index} references only {vertices} vertices")]
    InvalidSceneIndex {
        /// Invalid vertex index.
        index: u32,
        /// Uploaded vertex count.
        vertices: usize,
    },
    /// Camera vectors contain non-finite values or no usable direction.
    #[error("camera position and direction must be finite and non-zero")]
    InvalidCamera,
    /// The scene contains more indices than the GPU draw API can address.
    #[error("scene has too many indices")]
    TooManySceneIndices,
    /// A material batch has an invalid range or material index.
    #[error("scene contains an invalid material batch")]
    InvalidSceneBatch,
    /// Scene clusters are out of batch order or do not tile their batch.
    #[error("scene clusters do not tile their batches")]
    InvalidSceneCluster,
    /// A vertex references a plane-height entry the table does not have.
    #[error("scene vertex references plane height {plane} of {planes}")]
    InvalidPlaneReference {
        /// Invalid plane index.
        plane: u32,
        /// Uploaded plane count.
        planes: usize,
    },
    /// The reserved background ID was used for a scene surface.
    #[error("surface ID u32::MAX is reserved")]
    InvalidSurfaceId,
    #[error("surface IDs exceed the GPU storage buffer limit")]
    /// The surface bitset would exceed the storage buffer limit.
    TooManySurfaces,
    /// WebGL2 scene tables exceed the uniform-buffer fallback capacity.
    #[error("scene data exceeds the WebGL2 renderer's table limit")]
    WebGl2SceneTooLarge,
    #[error("map line coordinates must be finite")]
    /// A line endpoint has a non-finite coordinate.
    InvalidMapLine,
    #[error("too many map lines")]
    /// The map line buffer exceeds the supported index range.
    TooManyMapLines,
    #[error(
        "map view centre, scale, line width and grid must be finite, with a positive grid spacing"
    )]
    /// The map transform or grid spacing is invalid.
    InvalidMapView,
    #[error("palette must have whole rows of 256 RGBA8 colours")]
    /// Palette data does not contain whole rows of 256 RGBA8 colors.
    InvalidScreenPalette,
    /// A screen flash has an out-of-range or non-finite colour component.
    #[error("screen flash colour and strength must be finite values in 0..=1")]
    InvalidScreenFlash,
    #[error("screen images must be non-empty with two bytes per texel")]
    /// A screen image is empty or has the wrong number of texel bytes.
    InvalidScreenImage,
    #[error("screen images do not fit in one GPU texture")]
    /// The packed screen images exceed the texture limit.
    ScreenAtlasTooLarge,
    #[error("screen sprite references an unknown image or is not finite")]
    /// A sprite references an unknown screen image or has a non-finite transform.
    InvalidScreenSprite,
    #[error("world sprite images must be non-empty with two bytes per texel")]
    /// A world sprite image is empty or has the wrong number of texel bytes.
    InvalidWorldSpriteImage,
    #[error("world sprite images do not fit in one GPU texture")]
    /// The packed world sprites exceed the texture limit.
    WorldSpriteAtlasTooLarge,
    #[error("world sprite references an unknown image or is not finite")]
    /// A world sprite references an invalid image or has an invalid placement.
    InvalidWorldSprite,
    /// A screenshot was asked of a renderer with nothing to draw into.
    #[error("there is no drawable frame to take a screenshot of")]
    NothingToCapture,
    /// The GPU did not hand a screenshot back.
    #[error("could not read the screenshot back from the GPU")]
    ScreenshotReadback,
    /// A scene names more planes or sectors than the renderer can index.
    #[error("map has too many sectors for the renderer's plane-height table")]
    TooManyScenePlanes,
    #[error("plane-height table has {actual} entries; {expected} required")]
    /// The plane-height count differs from the scene layout.
    PlaneHeightCount {
        /// Entries required by this scene.
        expected: usize,
        /// Entries supplied by the caller.
        actual: usize,
    },
    /// A plane height or texture anchor is not a finite usable value.
    #[error("scene plane heights and texture anchors must be finite")]
    InvalidPlaneHeight,
    /// A vertex references a sector the light table does not have.
    #[error("scene vertex references light sector {sector} of {sectors}")]
    InvalidLightReference {
        /// Invalid light sector index.
        sector: u32,
        /// Uploaded sector count.
        sectors: usize,
    },
    /// A sector-light table is empty or has the wrong length.
    #[error("sector-light table has {actual} entries; {expected} required")]
    SectorLightCount {
        /// Entries required by this scene.
        expected: usize,
        /// Entries supplied by the caller.
        actual: usize,
    },
    /// A vertex references an entry the texture-scroll table does not have.
    #[error("scene vertex references texture scroll {entry} of {entries}")]
    InvalidScrollReference {
        /// Invalid entry.
        entry: u32,
        /// Entries of this scene.
        entries: usize,
    },
    /// A texture-scroll table has the wrong length.
    #[error("texture-scroll table has {actual} entries; {expected} required")]
    TextureScrollCount {
        /// Entries required by this scene.
        expected: usize,
        /// Entries supplied by the caller.
        actual: usize,
    },
    /// A per-batch material table does not match the uploaded batches.
    #[error("batch-material table has {actual} entries; {expected} required")]
    BatchMaterialCount {
        /// Entries required by this scene.
        expected: usize,
        /// Entries supplied by the caller.
        actual: usize,
    },
    /// The colormap has fewer rows than classic shading selects from.
    #[error("scene colormap has {rows} rows; at least {required} required")]
    TooFewColormapRows {
        /// Available light rows.
        rows: u32,
        /// Minimum number of light rows.
        required: u32,
    },
}
