# Rust crate architecture

The [workspace](../Cargo.toml) contains the `redlink` application, five
runtime libraries, and the `xtask` developer tool. Arrows point from each
crate to its direct workspace dependencies.

```text
redlink           ───► redlink-engine, redlink-render, redlink-resources, redlink-definitions, redlink-input
redlink-engine    ───► redlink-resources, redlink-definitions
redlink-render    ───► redlink-resources
redlink-resources ───► redlink-definitions
redlink-definitions, redlink-input and xtask have no workspace dependencies.
```

| Crate | Ownership |
| --- | --- |
| [`redlink`](../crates/app/src/main.rs) | Owns process and window lifetime, winit bindings and input routing, camera/session policy, and coordination between the libraries. |
| [`redlink-definitions`](../crates/definitions/src/lib.rs) | Defines shared IWAD identity, compatibility profiles, and classic map title fallbacks. Has no dependencies. |
| [`redlink-input`](../crates/input/src/lib.rs) | Owns device-independent actions, held state, one-shot requests, and relative look. Has no dependencies. |
| [`redlink-resources`](../crates/resources/src/lib.rs) | Owns WAD mounts, lookup, and decoded content. Keeps parser types behind its public API. |
| [`redlink-engine`](../crates/engine/src/lib.rs) | Owns gameplay rules and state, including the runtime level, Doom thing appearance/blocking definitions, specials, and automap. |
| [`redlink-render`](../crates/render/src/lib.rs) | Owns CPU scene construction, GPU resources, drawing, and presentation. Accepts explicit frame data through its own types. |
| [`xtask`](../xtask/src/main.rs) | Runs workspace checks and counts Rust source lines. |

## Runtime architecture guardrail

**What changes the world, and how does that world become a frame?**

A developer should be able to trace both paths from the code. Give each
gameplay change an engine operation with a clear owner. Keep its update order
visible and make it possible to exercise headlessly. In the frame path, show
which state each stage reads, where the app turns it into renderer data, and
where renderer feedback returns as an explicit input. Document shared
indices, units, and timing wherever they cross a crate boundary.

## Startup and frame flow

1. The application turns arguments into a launch request. The startup loader
   asks `redlink-resources` to mount the WADs, resolve the selected map, and
   decode the content. [Launch request](command-line-architecture.md#decision) ·
   [Resource loading sequence](resource-architecture.md#loading-sequence) ·
   [Startup loader](../crates/app/src/startup.rs)
2. The decoded map feeds the engine and renderer. The app asks the engine to
   resolve the compatibility profile using decoded map evidence. The engine
   builds `RuntimeLevel` for gameplay, and the renderer builds `MapScene` for
   drawing. The app combines the scene and decoded assets into the renderer's upload types
   when it opens a session. [Runtime ownership](player-movement-architecture.md#runtime-ownership-and-data-flow) ·
   [CPU scene builder](../crates/render/src/scene/mesh/mod.rs) ·
   [Scene upload adapter](../crates/app/src/scene_upload.rs)
3. The app's event loop maps winit events through its binding and routing
   adapter into `redlink-input` semantic actions and state. During an update,
   the app translates those values into engine `PlayerCommand`s and
   camera/session operations. On redraw, the session samples the HUD before
   advancing the runtime, then synchronizes the camera and world from the
   resulting state. It finishes the flash, menu, and screen sprite updates
   before the renderer draws and presents the frame.
   [App session](../crates/app/src/session.rs)
4. Visibility sampling is a return path across the same boundary. The
   renderer reports visible surface IDs. The app resolves them to level line
   indices and passes those to the engine automap.
   [Automap line mapping](automap-architecture.md#line-mapping)

### Shared map indices

The decoded map supplies the linedef, sector, and normalized subsector order
used by the engine and renderer. Runtime linedefs keep their decoded indices.
Scene setup uses those indices to match scrolling actions to decoded sides.
Plane heights and light levels use decoded sector order. Visibility IDs
refer to decoded linedefs or normalized subsectors. BSP normalization may
append synthetic subsectors while keeping the original indices stable.

The engine and renderer resolve the base sector from the same ordered segs.
The renderer can override which sector supplies a self-referencing plane.
That override changes the drawn plane without changing the subsector its
visibility ID represents.

## Where to make a change

| Change | Start in | Details |
| --- | --- | --- |
| WAD lookup, overrides, and decoded records | `redlink-resources` | [Current resource implementation](resource-architecture.md#current-implementation) |
| Movement and collision | `redlink-engine::player` and `level` | [Collision contract](player-movement-architecture.md#collision-and-movement-contract) |
| Special definitions, decoding, and sector behavior | `redlink-engine::specials` | [Typed special translation](sector-movers-architecture.md#specials-translate-into-a-typed-semantic-model) · [Compatibility status](sector-movers-architecture.md#compatibility-status) |
| Shared IWAD identity types and compatibility profiles | `redlink-definitions` | [Game content model](game-content-model.md) |
| Compatibility selection from decoded map evidence | `redlink-engine::compatibility_for_map` | [Compatibility profiles](sector-movers-architecture.md#compatibility-profiles) |
| Device-independent actions and camera input values | `redlink-input` | [Platform and rendering architecture](platform-rendering-architecture.md#current-scope) |
| Per-map encoding and action interpretation | `redlink-resources::MapFormat` and `redlink-engine::specials` | [Map encoding and action dialect](sector-movers-architecture.md#map-encoding-action-dialect-and-compatibility-profile) |
| CPU geometry and surface ownership | `redlink-render::mesh` | [Scene source](../crates/render/src/scene/mesh/mod.rs) · [Height-dependent wall geometry](classic-rendering-architecture.md#decision-an-opening-relative-vertex-form) |
| GPU uploads, culling, shading, or presentation | `redlink-render` | [Renderer responsibilities](platform-rendering-architecture.md#responsibilities) · [Palette and colormap shading](classic-rendering-architecture.md#decision-palette-indices-and-the-colormap-on-the-gpu) |
| Automap semantics, controls, or drawing | Engine, app, or renderer according to the responsibility | [Automap ownership](automap-architecture.md#ownership) · [Controls](automap-architecture.md#application-controls) · [Rendering](automap-architecture.md#rendering) |
| Physical bindings, input routing and capture, launch, window events, and crate adapters | `redlink` | [Launch options](command-line-architecture.md#initial-option-surface) · [Platform boundary](platform-rendering-architecture.md#dependency-direction) |
| Check sequence or source counts | `xtask` | [Required verification](engineering-standards.md#required-verification) |

## Headless entry points

The resources and engine tests exercise decoding and simulation without a
window. Run `cargo test -p redlink-render scene::mesh` for CPU scene tests.
The app's `--inspect-iwad`, `--inspect-map-geometry`, and `--inspect-gpu`
flags inspect resources, CPU scene geometry, and adapters respectively.
Renderer tests can also exercise pipelines when a GPU adapter is available.
[GPU validation](platform-rendering-architecture.md#gpu-validation-in-tests) ·
[Compatibility evidence standard](compatibility-status.md#evidence-standard)
