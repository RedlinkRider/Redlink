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

When an IWAD is supplied, the application resolves its overridden `PLAYPAL` and
`TITLEPIC` resources, converts the title image to RGBA8, and gives it to the
renderer for an sRGB texture upload. A backend-neutral WGSL pipeline presents
the image with nearest filtering and aspect-preserving letterboxing. The source
image does not impose a fixed render or window resolution.

Input translation beyond Escape-to-quit, 3D render pipelines, depth buffers,
SDL-to-engine movement translation, composite Doom textures and 3D WAD-derived
drawing are not implemented. The
engine can now convert a strictly decoded map into an untextured CPU wall mesh:
one-sided lines close their sector, while two-sided lines emit only lower and
upper height differences around the opening. It also derives a provisional
camera from the player-one start. A renderer-independent noclip controller can
apply frame-time-scaled movement and mouse-style yaw/pitch deltas to that
camera. Floors, ceilings, containing-sector floor lookup, SDL relative-mouse
capture, GPU upload and the 3D pipeline remain incremental work with
non-interactive tests for policy and targeted integration checks for platform
behavior.
