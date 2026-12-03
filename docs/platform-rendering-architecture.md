# Platform and rendering architecture

This document defines Redlink's platform and graphics boundaries. It applies to
window creation, operating-system events, user input, GPU access and frame
presentation.

## Dependency direction

The current dependency direction is:

```text
redlink application
        |
        +----------> SDL3
        |
        v
redlink-render ----> wgpu
```

The application owns process lifetime and the platform event loop. The render
crate owns GPU resources and rendering implementation. Neither layer owns
gameplay policy.

SDL3 is the platform boundary for native windows, display information and input
events. Redlink uses the `sdl3` Rust bindings with raw-window-handle integration
enabled. SDL types remain at the application/platform boundary; engine and
renderer APIs use Redlink-owned types where information must cross that
boundary.

`redlink-render` uses `wgpu` for GPU device access, command submission and
presentation. SDL's rendering and GPU APIs are not part of the renderer. An SDL
window supplies the raw window and display handles required to create a wgpu
surface, while rendering policy and GPU resource ownership remain in
`redlink-render`.

## Responsibilities

The application/platform layer owns:

* SDL initialization and shutdown;
* window creation, resizing, fullscreen state and high-DPI information;
* event pumping and conversion into Redlink-owned input and window events;
* relative mouse mode, input capture and controller discovery; and
* coordinating surface recreation with the renderer.

The render crate owns:

* wgpu instance, adapter, device, queue and surface state;
* surface format, present mode and capability selection;
* render pipelines, shaders, GPU buffers, textures and samplers;
* frame acquisition, command encoding, submission and presentation; and
* recovery from documented surface errors without changing gameplay state.

The engine owns simulation state and gameplay interpretation of input. Platform
events do not directly mutate game state, and rendering consumes snapshots or
explicit render data rather than owning simulation objects.

The renderer is expected to do as much work as the GPU can do well (see
[Performance](engineering-standards.md#performance)). When GPU results feed
gameplay, such as which surfaces were visible this frame, the renderer reports
them as opaque, Redlink-defined data. It reads them back asynchronously, and
the application passes them to an explicit engine operation. The renderer
never holds or mutates the gameplay state those results inform.

## Virtual screen graphics

Classic on-screen graphics (status bar, HUD, menus, automap mark digits) are
placed on a 320x200 virtual screen drawn by `crates/render/src/screen.rs`.

Decision (project owner): the virtual screen keeps its original 4:3 display
shape, so virtual pixels are 1.2 times taller than wide, as on CRT displays.
It fits the frame height and is centred; a frame narrower than 4:3 fits its
width instead. Alternatives considered were square pixels (simpler, but
graphics look about 17% squatter than intended) and integer-only scaling
(crisp, but bordered at most window sizes).

* Images use the scene's two-byte texel format (palette index, coverage) and
  are packed once into one shelf-packed atlas with a 256-colour palette
  texture. A screen-image set beyond one device texture is rejected.
* Each placed image is one instance of one draw. The fragment shader fetches
  exact texels without filtering, so pixel art stays crisp and atlas
  neighbours cannot bleed.
* Placed images are drawn in order in a colour-only pass after the scene or
  automap, so one pipeline serves both and frames without placed images pay
  nothing.
* Not yet supported: per-image scaling, translucency, colour translation and
  palette effects such as damage flashes.

## GPU pass timing

`crates/render/src/timing.rs` times passes with timestamp queries when the
adapter offers `TIMESTAMP_QUERY`, which the renderer then requests. A timed
frame writes timestamps at the beginning and end of each pass through the
pass descriptors (core WebGPU, no in-pass queries), resolves them, and reads
them back asynchronously with one readback in flight; frames in between are
not timed. Results are accumulated per pass and taken by `--frame-stats`. On
the GL backend timing is disabled: Mesa GL timestamps were observed running
backwards between passes. Measurements apply to the system and scene
measured and are not benchmarks.

Baseline before changing batching or uploads (`--frame-stats`, release
build, Vulkan, Intel UHD Tiger Lake GT1, start view, two runs each):

| Map | Lines | Triangles | Batches | Materials | Textures ms | Scene ms | Upload ms | Main pass ms |
|---|---|---|---|---|---|---|---|---|
| Freedoom 2 MAP01 | 1,274 | 5,258 | 2,306 | 85 | 69 | 1.3–1.6 | 3.3–3.5 | 2.65 |
| Freedoom 2 MAP12 | 7,245 | 28,124 | 11,191 | 248 | 67–70 | 6.7–7.0 | 9.2–9.7 | 4.6–4.7 |
| 1024cla2 MAP25 | 8,582 | 35,544 | 12,625 | 160 | 132–133 | 8.0–8.3 | 11.9–12.1 | 4.2–5.4 |

Startup is dominated by composing every wall texture in the mounted WADs,
although a map uses only some of them; flats take about 1 ms. Resolving each
patch name by key instead of scanning every lump, and decoding each patch
once, cut composing from 67 to 47 ms (Freedoom 2) and from 138 to 93 ms
(with 1024cla2). Composing each texture on first use instead cut texture
loading to 21 ms and 42 ms, most of it decoding every patch, with 1–2 ms more
in building the scene, which now composes the textures it uses. Decoding the
patches in parallel (12 hardware threads) cut texture loading further to
6–7 ms and 12 ms. Creating the
window and renderer took a further 48–72 ms. Building the scene takes a few
milliseconds. Each batch is one draw call, and batches merge only
consecutive geometry of one material in map order, so the scene has 50 to 80
times more batches than materials; the main pass time grows with them. The
whole map is drawn every frame, without culling. Sonic.wad MAP27 (Hexen
format) and FrozenT.wad MAP01 (a PNG sky) could not be measured: the scene
builder rejects Hexen maps and the undecodable sky stops startup.

The scene builder now orders geometry by material
(`crates/engine/src/scene/grouping.rs`), so each material is one batch;
only switch surfaces keep batches of their own. Measured A/B on the same
setup (second 5 s window, alternating runs):

| Map | Batches | Main pass ms | Mean frame ms |
|---|---|---|---|
| Freedoom 2 MAP01 | 2,306 → 79 | 2.67 → 2.28 | 3.32 → 3.06 |
| Freedoom 2 MAP12 | 11,191 → 251 | 3.60–4.20 → 2.60–2.63 | 6.15–6.98 → 3.14–3.32 |
| 1024cla2 MAP25 | 12,625 → 168 | 3.25–4.13 → 2.29–2.59 | 6.75–7.86 → 3.41–5.40 |

Ordering adds 0.3–0.5 ms to building the scene. Frame time fell more than
the main pass did, so issuing the draw calls was much of the earlier cost.
The pipeline depth-tests every surface without blending, so draw order does
not change the image, except where two surfaces coincide exactly; there the
first drawn now differs.

The main pass then scaled with window pixels (a quarter of the pixels took
0.60 ms instead of 1.96–2.19 ms on 1024cla2 MAP25), and a build that never
discarded took half as long, because a pipeline whose shader may discard
loses early depth rejection. Materials with a transparent texel (6 of 248 on
Freedoom 2 MAP12, 12 of 160 on 1024cla2 MAP25) now use their own pipeline,
drawn after the opaque one. Measured A/B (valid alternating runs; runs that
caught keyboard input and showed the automap were discarded): main pass
1.41–1.59 → 0.81 ms on Freedoom 2 MAP01, 1.91 → 0.85–0.95 ms on MAP12 and
1.94–2.22 → 1.33–1.89 ms on 1024cla2 MAP25. The rest is overdraw that early
rejection removes only where nearer surfaces happen to be drawn first.

Alternative considered: a depth-only pre-pass over opaque materials, so
each visible pixel is shaded once. Measured A/B on settled views, two
alternating runs each, main pass: 0.75 → 0.63 ms on Freedoom 2 MAP01,
0.93 → 0.81 ms on MAP12 and 1.40 → 1.27 ms on 1024cla2 MAP25, but
2.28 → 2.53 ms on Ancient Aliens MAP29, because it doubles the geometry
work. At a quarter of the pixels the main pass took 0.52 ms instead of
1.27 ms on MAP25 (35,544 triangles, with the pre-pass) and 1.39 ms instead
of 2.28 ms on MAP29 (143,462 triangles): about 0.3 ms and 1.1 ms of it does
not scale with pixels. On vast maps geometry is half the pass, so
view-dependent culling comes first; the pre-pass is worth measuring again
once culling has cut the geometry drawn.

For culling, the scene builder then splits each material batch into
clusters by 1,024-unit map cell (`SceneCluster`), each with an index range
and its horizontal bounds. Cells are ordered along a Z-order curve, so
clusters that are neighbours in index order tend to be neighbours on the
map, and visible ones can be merged into one draw. Cluster counts: 425 on
1024cla2 MAP25, 1,472 on Freedoom 2 MAP12 and 2,703 on Ancient Aliens MAP29.
Splitting adds a few milliseconds to MAP29's 40–46 ms scene build, within
run-to-run noise.

Each frame the renderer then tests every cluster's bounds against the view
frustum (`crates/render/src/scene/culling.rs`) and draws the visible
clusters of a batch, merging neighbours in index order into one draw. The
vertical extent of every cluster is the lowest to highest live plane height
of the map, so moving sectors and pitched views stay conservative. Start
views face across most of their maps, so culling drew 86% of the indices of
Ancient Aliens MAP29, 94% on 1024cla2 MAP25 and 66% on Freedoom 2 MAP12;
over eight view directions from the MAP29 start it drew 1–90%, 37% on
average. Measured A/B, two alternating runs each, main pass at the start
view: 2.39 → 2.28 ms on MAP29, 1.40 → 1.39 ms on MAP25 and 0.96 → 0.92 ms
on MAP12. With the view turned on MAP29 (a temporary probe; the machine
was slower in this session, so only the pairs compare): 2.70 → 2.11 ms at
90° and 2.85 → 2.12 ms at 180°. That 2.1 ms with about 5% of the geometry
left is not geometry work. A probe that shaded the sky one flat colour
took that view from 1.45 to 0.78 ms (two runs each, in a faster session),
and a quarter of the pixels took 0.36 ms: shading sky pixels is about half
of it. Drawing the sky material after all others, so that early depth
rejection skips sky hidden behind walls, gave inconsistent results while
other applications shared the GPU, and was not kept.

## GPU validation in tests

naga validation in unit tests checks each shader alone. Mismatches between a
shader and its pipeline or bind-group layout surface only when wgpu creates
the pipeline. `DevicePipelines` holds every pipeline the renderer creates at
start-up, and the `tests::gpu` smoke test builds it on any available adapter
for two output formats; a new start-up pipeline belongs in `DevicePipelines`
so the test covers it. Without an adapter or device the test prints
`SKIPPED` and passes; that is an environment limitation and must not be
reported as a passed GPU check. Draw-time validation (attachment formats,
bindings set at draw time) is not covered.

## Dependency configuration

The `sdl3` wrapper has default features disabled and enables only
`raw-window-handle`. The underlying bindings locate SDL3 through the supported
native discovery mechanisms. Development environments therefore need a
compatible SDL3 development library until Redlink defines a distribution and
bundling policy.

The wgpu dependency has default features disabled and explicitly enables the
DX12, Metal, Vulkan, GLES and WebGPU backends together with WGSL, standard
library support and its recommended locking implementation. Backend availability
still depends on the compilation target and runtime graphics drivers. Supporting
a backend in the dependency graph is not a claim that Redlink has implemented
or tested that target.

Both dependencies contain platform-specific and unsafe implementation code.
Redlink additionally contains one audited unsafe surface-creation function in
`crates/render/src/surface_target.rs`. SDL3 deliberately keeps `Window` from
being `Send` or `Sync`, so Redlink does not claim either property. Instead, the
application safely captures its raw window and display handles in a private
renderer-owned target whose lifetime borrows the SDL window. The audited
function passes those handles to wgpu's explicit raw-handle API, and the
resulting surface retains that lifetime so it cannot outlive the window. SDL
creation, event handling, window access and destruction remain on the
application thread. All other Redlink-owned code keeps unsafe denied.

`pollster` is used only to complete wgpu's asynchronous adapter and device
requests during synchronous application startup. It is not an application
async runtime.

## Graphics backend selection

Redlink renders through wgpu rather than an API-specific renderer. Automatic
selection is the default: wgpu chooses a compatible adapter and native backend
from those compiled for the target. Vulkan and GLES are available on Linux,
Direct3D 12 on Windows, and Metal on Apple platforms. Rendering code and WGSL
shaders must remain backend-neutral; narrowly documented driver workarounds are
the only intended exception.

wgpu's GL backend needs the window system's display connection when its
instance is created on Linux, as an owned `Send + Sync + 'static` value that
neither SDL3 0.22 nor wgpu 30 provides safely. The renderer passes the audited
`DisplayConnection` (see the unsafe-code rule in the engineering standards)
for Wayland and Xlib displays; other platforms create the instance without
one. Verified on Mesa Intel (Tiger Lake GT1): GL and Vulkan each start and
render under both Wayland and X11 (XWayland). Without it GL could not create
a surface on Linux, which excluded systems whose GPU supports GL 4.3 or GLES
3.1 but has no working Vulkan driver.

wgpu 30's GL backend offers only vsync-paced (`Fifo`) presentation outside
Windows, so vsync cannot be turned off there; `Renderer::set_vsync` reports
this. On the system above, GL frames were held at the refresh rate (10.0 ms
at 99.9 Hz under Wayland, 7.0 ms at 144 Hz under XWayland). With Mesa's
`vblank_mode=0`, GL took 3.9 ms against Vulkan's 2.8 ms per frame under
Wayland, and 2.5–2.6 ms against 1.4 ms under XWayland (p50, Freedoom 2 MAP01,
alternating runs).

wgpu's `WGPU_BACKEND` environment variable can constrain development runs, for
example to `vulkan` or `gl`. Redlink's existing `--renderer` option remains a
placeholder until it is replaced or refined into a validated
`--graphics-backend auto|vulkan|gl|dx12|metal` interface. The
`--inspect-gpu` command reports the available adapters, their backend, device
type and driver, and the automatic choice, so backend problems can be
reproduced without adding temporary logging.

The window surface always follows the platform-provided pixel dimensions.
Backend selection does not impose a fixed rendering resolution; any later
internal-resolution or scaling policy is a separate renderer decision.

## Deferred distribution and target decisions

Native SDL3 distribution is an unresolved release concern, not merely a local
development detail. Before Redlink publishes binaries, it must choose and test
a policy for every supported target. The viable policies include requiring a
system SDL3 installation, shipping the SDL3 shared library, or building and
statically linking a pinned SDL3 release. That decision must account for:

* reproducible local, CI and cross-compilation builds;
* discovery of the development library versus loading the runtime library;
* installation layout, runtime search paths and platform packaging rules;
* SDL version compatibility and responsibility for security updates;
* the extra native build toolchain and system dependencies needed when SDL is
  built from source; and
* license notices and other obligations for every distributed binary and
  library.

The current system-library configuration is suitable for development, but is
not yet a distribution policy or a portability guarantee. Static and shared
release builds require explicit testing rather than an assumption that a
successful development build covers them.

Redlink will not support WebAssembly or browser targets. This is a final scope
decision, not a provisional omission or deferred roadmap item. The enabled
wgpu `webgpu` feature records backend capability only; it is not a commitment
to compile for or distribute a browser build. Redlink will retain its native
SDL3 platform boundary and will not maintain a separate browser event-loop,
input, filesystem, audio, packaging or testing path.

The locked web-rendering Rust dependency closure inspected for this decision
contained no Apache-2.0-only crate: wgpu and its browser-side dependencies were
available under MIT-compatible options. That did not change the scope decision.
Separately, the unconditional SDL3 application dependency failed to compile for
`wasm32-unknown-unknown`, confirming that browser support would have required a
separate target-specific platform boundary.

## Deferred supporting dependencies

Supporting crates are introduced when the subsystem that owns their use is
implemented, rather than being added as unused workspace dependencies.

* `glam` is the preferred math crate for camera, transform, projection and
  render-geometry work. Add it with the first code that consumes those types,
  and keep gameplay-domain units and invariants explicit at API boundaries.
* `bytemuck` is the preferred conversion layer for Redlink-owned GPU vertex,
  index and uniform representations when buffer uploads are implemented. It is
  not a parser for untrusted WAD bytes; external content continues through
  validated `crustywad` decoding before conversion to GPU data.
* `bitflags` is appropriate when the engine first models combinable map,
  gameplay, input or renderer flags. Flag types must preserve unknown external
  bits where compatibility requires them.
* `slotmap` is reserved for dynamic objects that need deletion-safe,
  generation-checked handles, such as runtime entities or transient render
  objects. The append-only resource store does not currently need it.
* `byteorder` is not planned as a direct dependency. Standard integer byte
  conversions cover isolated fields, while structured Doom-format decoding is
  already owned by `crustywad` and its parsing stack.

This order reflects expected implementation pressure: `glam` and `bytemuck`
arrive with real rendering data, `bitflags` with map or gameplay semantics, and
`slotmap` only when dynamic lifetime management demonstrates the need.

## Current scope

The application creates a resizable, high-pixel-density SDL3 window and owns its
event loop. `redlink-render` creates and configures the wgpu surface, adapter,
device and queue, then clears and presents each frame. Pixel-size changes,
minimization, temporary surface unavailability, outdated configurations and
lost-surface recreation have explicit handling.

When an IWAD is supplied, the application selects and strictly decodes a map,
then converts it into the engine's provisional map scene. Invalid optional
`BLOCKMAP` acceleration data is discarded after an otherwise strict decode,
because rendering does not consume it. The renderer uploads
that backend-neutral scene into vertex and index buffers plus a per-sector
plane-height storage buffer that the vertex shader resolves heights and
pegged texture coordinates from, uses a WebGPU-style
perspective camera and depth buffer, and draws material batches with composed
classic wall textures and flats. Materials are palette-index textures with
nearest filtering and repeat addressing, shaded through the `COLORMAP` by
sector light as described in
[Classic scene rendering](classic-rendering-architecture.md); transparent
composite holes are discarded.

The application translates physical WASD state and relative mouse movement
into renderer-neutral command and look values. The normal path advances the
engine's physical player with bounded elapsed time and derives the camera from
its `f64` map-space body; a checked adapter converts finite, representable
values into the renderer's `f32` coordinates. Pitch remains presentation-only.
`--noclip` explicitly selects the earlier free-flight camera for development.
Escape releases the mouse before a subsequent Escape exits, and clicking the
window captures it again. Focus loss clears held input and releases the mouse;
a capture dropped that way resumes when focus returns, while a mouse released
with Escape stays released. A frame that cannot be presented because the
surface is suspended or unavailable is followed by a short pause so the loop
does not spin while the window is minimized or hidden. SDL event types remain
outside the engine and renderer.

The scene builder currently supports classic Doom-format maps only. One-sided
lines use their middle texture, while two-sided lines use lower and upper
textures for height differences around the opening. Classic offsets and
upper/lower pegging flags are applied. The engine reconstructs every plane
polygon from the BSP cell: it clips a map-wide seed through the path to the
leaf, then applies the inward half-planes of the leaf's explicit segs. A
subsector's seg run is not assumed to be its complete polygon boundary, because
BSP partition edges are commonly implicit in that run. Closed seg chains are
recorded only as diagnostic provenance, not as an alternate rendering path. A
reconstructed cell that still touches the artificial seed is skipped as
unbounded instead of becoming a surface in non-playable void. These planes
provide
world-aligned, repeating floor and ceiling flats. `F_SKY1` planes are drawn
as the classic sky backdrop, and two-sided middle textures once in their
opening. Classic animated textures and flats change through a per-batch
material table.
Separately, the engine now builds gameplay-owned runtime topology, locates
sectors through the loaded BSP, rebuilds an overflow-safe collision line grid,
and simulates player collision, stepping, gravity, wall sliding and grounded
damping. The use action and classic manual doors move sector ceilings in fixed
steps; see [Line specials and sector movers](sector-movers-architecture.md).
Actor collision, other moving sectors and other line/sector specials remain
unimplemented.

The map runtime is deliberately split into BSP traversal and geometry modules,
but that boundary must not imply that seg fragments alone are exact subsector
geometry. An earlier implementation made that mistake after the split: it
required each seg run to close, dropping leaves with implicit partition edges;
convex-hull fallbacks then invented surfaces across the missing boundaries.
Plane reconstruction therefore remains owned by the BSP-cell algorithm, with
ordered polygon clipping as a tested invariant. The headless geometry command
checks cell boundedness and fan-triangulation validity; rendered or image-based
checks remain necessary for visual correctness.
The earlier title-image upload path remains renderer capability but is not the
current IWAD startup presentation.

The current map-to-scene and scene-rendering pipeline is an early proof of
concept, not a scalability baseline. It produces missing plane triangles and
has shown qualitative performance problems on Ancient Aliens MAP29, whose
approximate scale is 19,500 vertices, 23,000 linedefs, 40,000 sidedefs and 3,500
sectors. These figures record the observed workload, not a controlled benchmark
or an acceptable upper limit. Redlink is intended to support maps substantially
larger than this.

No Redlink BSP construction, traversal, visibility or culling algorithm has
been selected yet. Reading a WAD's node records and temporarily using subsector
data for geometry must not be mistaken for an established BSP architecture.
Future work must revisit plane reconstruction, spatial indexing, visibility,
batching, GPU uploads and profiling together; it must not optimize around MAP29
as a maximum-size target.
