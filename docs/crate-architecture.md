# Rust crate architecture

The [workspace](../Cargo.toml) contains the `redlink` application, three
runtime libraries, and the `xtask` developer tool. Arrows point from each
crate to its direct workspace dependencies.

```text
redlink ───► redlink-engine ───► redlink-resources
    ├──────────────────────────► redlink-resources
    └──────► redlink-render

xtask
```

| Crate | Ownership |
| --- | --- |
| [`redlink`](../crates/app/src/main.rs) | Owns process and window lifetime. Translates input, coordinates the libraries, and adapts engine and resource data for the renderer. |
| [`redlink-resources`](../crates/resources/src/lib.rs) | Owns WAD mounts, lookup, and decoded content. Keeps parser types behind its public API. |
| [`redlink-engine`](../crates/engine/src/lib.rs) | Owns gameplay rules and state, including the runtime level and automap. Builds the CPU-side scene. |
| [`redlink-render`](../crates/render/src/lib.rs) | Owns GPU resources, drawing, and presentation. Accepts explicit upload data through its own types. |
| [`xtask`](../xtask/src/main.rs) | Runs workspace checks and counts Rust source lines. |

## Startup and frame flow

1. The application turns arguments into a launch request. The startup loader
   asks `redlink-resources` to mount the WADs, resolve the selected map, and
   decode the content. [Launch request](command-line-architecture.md#decision) ·
   [Resource loading sequence](resource-architecture.md#loading-sequence) ·
   [Startup loader](../crates/app/src/startup.rs)
2. The decoded map feeds two engine paths. `RuntimeLevel` carries the map
   used for gameplay, while `MapScene` describes what can be drawn. The app
   combines the scene and decoded assets into the renderer's upload types
   when it opens a session. [Runtime ownership](player-movement-architecture.md#runtime-ownership-and-data-flow) ·
   [CPU scene builder](../crates/engine/src/scene/mod.rs) ·
   [Scene upload adapter](../crates/app/src/scene_upload.rs)
3. On redraw, the app turns input and elapsed time into engine operations.
   The session sends the renderer the camera and current drawing data, such
   as plane heights and material choices. The renderer draws and presents
   the frame. [App session](../crates/app/src/session.rs)
4. Visibility sampling is a return path across the same boundary. The
   renderer reports visible surface IDs. The app resolves them to level line
   indices and passes those to the engine automap.
   [Automap line mapping](automap-architecture.md#line-mapping)

## Where to make a change

| Change | Start in | Details |
| --- | --- | --- |
| WAD lookup, overrides, and decoded records | `redlink-resources` | [Current resource implementation](resource-architecture.md#current-implementation) |
| Movement and collision | `redlink-engine::player` and `level` | [Collision contract](player-movement-architecture.md#collision-and-movement-contract) |
| Special definitions, decoding, and sector behavior | `redlink-engine::specials` | [Typed special translation](sector-movers-architecture.md#specials-translate-into-a-typed-semantic-model) · [Compatibility status](sector-movers-architecture.md#compatibility-status) |
| Compatibility profile selection and predicates | `redlink-engine::compat` | [Compatibility profiles](sector-movers-architecture.md#compatibility-profiles) |
| CPU geometry and surface ownership | `redlink-engine::scene` | [Scene source](../crates/engine/src/scene/mod.rs) · [Height-dependent wall geometry](classic-rendering-architecture.md#decision-an-opening-relative-vertex-form) |
| GPU uploads, culling, shading, or presentation | `redlink-render` | [Renderer responsibilities](platform-rendering-architecture.md#responsibilities) · [Palette and colormap shading](classic-rendering-architecture.md#decision-palette-indices-and-the-colormap-on-the-gpu) |
| Automap semantics, controls, or drawing | Engine, app, or renderer according to the responsibility | [Automap ownership](automap-architecture.md#ownership) · [Controls](automap-architecture.md#application-controls) · [Rendering](automap-architecture.md#rendering) |
| Launch, input, window events, or conversions between crates | `redlink` | [Launch options](command-line-architecture.md#initial-option-surface) · [Platform boundary](platform-rendering-architecture.md#dependency-direction) |
| Check sequence or source counts | `xtask` | [Required verification](engineering-standards.md#required-verification) |

## Headless entry points

Run `cargo test -p redlink-resources` or `cargo test -p redlink-engine` to
exercise decoding, simulation, and CPU scene construction without a window.
The app's `--inspect-iwad`, `--inspect-map-geometry`, and `--inspect-gpu`
flags inspect resources, CPU scene geometry, and adapters respectively.
Renderer tests can also exercise pipelines when a GPU adapter is available.
[GPU validation](platform-rendering-architecture.md#gpu-validation-in-tests) ·
[Compatibility evidence standard](compatibility-status.md#evidence-standard)
