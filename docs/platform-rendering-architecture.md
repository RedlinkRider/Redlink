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

wgpu's `WGPU_BACKEND` environment variable can constrain development runs, for
example to `vulkan` or `gl`. Redlink's existing `--renderer` option remains a
placeholder until it is replaced or refined into a validated
`--graphics-backend auto|vulkan|gl|dx12|metal` interface. A future diagnostics
command should report the selected backend, adapter, device type and driver so
backend problems can be reproduced without adding temporary logging.

The window surface always follows the platform-provided pixel dimensions.
Backend selection does not impose a fixed rendering resolution; any later
internal-resolution or scaling policy is a separate renderer decision.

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
that backend-neutral scene into vertex and index buffers, uses a WebGPU-style
perspective camera and depth buffer, and draws material batches with composed
classic wall textures and flats. Materials use sRGB RGBA textures, nearest filtering and
repeat addressing; transparent composite holes are discarded.

The application translates physical WASD, Space and left-Control state plus
relative mouse movement into semantic noclip camera input. Escape releases the
mouse before a subsequent Escape exits; clicking the window captures it again,
and focus loss clears held input. Frame timing uses a bounded real-time delta.
SDL event types remain outside the engine and renderer.

The scene builder currently supports classic Doom-format maps only. One-sided
lines use their middle texture, while two-sided lines use lower and upper
textures for height differences around the opening. Classic offsets and
upper/lower pegging flags are applied. The engine conservatively forms convex
subsector planes from explicit seg endpoints. It skips underdetermined leaves
instead of extending BSP cells into non-playable void. These planes provide
world-aligned, repeating floor and ceiling flats. `F_SKY1` ceilings remain
omitted until a view-dependent sky pass exists. Two-sided masked middle textures, lighting,
texture animation, containing-sector floor lookup, collision, actor simulation
and Doom player physics remain incremental work.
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
