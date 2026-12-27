# Rust crate architecture

The [workspace](../../Cargo.toml) contains the `redlink` application, eight runtime libraries, the `redlink-devtools`
developer tools, the `redlink-samples` snippets, and the `xtask` workspace tool. Arrows point from each crate to its
direct workspace dependencies.

```text
redlink           ───► redlink-engine, redlink-render, redlink-resources, redlink-definitions, redlink-input, redlink-ui,
                       redlink-devtools, redlink-scene, redlink-audio (native)
redlink-devtools  ───► redlink-engine, redlink-render, redlink-resources, redlink-definitions, redlink-scene
redlink-samples   ───► Redlink library crates as needed (examples only)
redlink-engine    ───► redlink-definitions
redlink-audio     ───► redlink-resources
redlink-render    ───► redlink-resources
redlink-scene ─► redlink-engine, redlink-render, redlink-resources, redlink-definitions
redlink-ui        ───► redlink-render, redlink-resources
redlink-resources ───► redlink-definitions
redlink-definitions, redlink-input and xtask have no workspace dependencies.
```

| Crate | Ownership |
| --- | --- |
| [`redlink`](../../crates/app/src/main.rs) | Owns process and window lifetime, winit bindings and input routing, camera/session policy, and coordination between the libraries. |
| [`redlink-definitions`](../../crates/definitions/src/lib.rs) | Defines shared IWAD identity, lump names, the decoded map records, compatibility profiles, the original game strings, map titles and finale texts, par times, intermission maps, the cast call, and the original's numbered actors, weapons, states, sprites and sounds. Depends on no other crate but Serde, which [saved games](saved-games.md) use. |
| [`redlink-input`](../../crates/input/src/lib.rs) | Owns device-independent actions, held state, one-shot requests, and relative look. Has no dependencies. |
| [`redlink-resources`](../../crates/resources/src/lib.rs) | Owns WAD mounts, lookup, and decoded content. Keeps parser types behind its public API. |
| [`redlink-engine`](../../crates/engine/src/lib.rs) | Owns gameplay rules and state, including the runtime level, Doom thing appearance/blocking definitions, specials, and automap. Builds a level from a map's `MapData`; it does not read WADs. |
| [`redlink-audio`](../../crates/audio/src/lib.rs) | Owns stereo sound-effect mixing, music synthesis and native device output. See [Audio architecture](audio.md). |
| [`redlink-render`](../../crates/render/src/lib.rs) | Owns CPU scene construction, GPU resources, drawing, and presentation. Accepts explicit frame data through its own types. |
| [`redlink-scene`](../../crates/scene/src/lib.rs) | Prepares map meshes, indexed artwork, and sprite placements from engine state and WAD resources. |
| [`redlink-ui`](../../crates/ui/src/lib.rs) | Owns reusable WAD-backed screen presentation: bitmap-font layout, screen composition helpers, both HUDs, the menu pages and the developer menu. It emits renderer sprite batches and UI actions, not gameplay mutations. |
| [`redlink-devtools`](../../crates/devtools/src/lib.rs) | Owns the developer tools: the IWAD, GPU, map geometry, line specials and actor simulation reports, the frame statistics, the view snapshot, the view coverage report, and the play probe. Uses the libraries' public APIs only. |
| [`redlink-samples`](../../crates/samples/src/lib.rs) | Holds the demo snippets as examples. Uses the libraries' public APIs only. |
| [`xtask`](../../xtask/src/main.rs) | Runs workspace checks, including the devtools dependency check, and counts Rust source lines. |

## Runtime architecture guardrail

**What changes the world, and how does that world become a frame?**

A developer should be able to trace both paths from the code. Give each gameplay change an engine operation with a clear
owner. Keep its update order visible and make it possible to exercise headlessly. In the frame path, show which state
each stage reads, where the app turns it into renderer data, and where renderer feedback returns as an explicit input.
Document shared indices, units, and timing wherever they cross a crate boundary.

## Crate modularity

The library crates must be usable without the app. Two crates prove it:

* `redlink-devtools` gathers every developer tool: the IWAD, GPU, map geometry, line specials and actor simulation
  reports, the frame statistics, the view snapshot, the view coverage report and the play probe. The app reaches it
  only through its optional `devtools` feature. The play probe is a separate program, `redlink-probe`, which the app
  doesn't contain.
* `redlink-samples` holds short, standalone examples such as
  [loading a map](../../crates/samples/examples/read_map.rs) and
  [drawing an offscreen view](../../crates/samples/examples/offscreen_view.rs). Other crates and
  workflows must not rely on samples. Dependencies belong to the examples and may grow to cover
  any of the Redlink libraries within the dependency rules below. `cargo xtask check` compiles
  the examples.

Their documents live in [docs/developer-tools](../developer-tools/README.md). Neither may depend on the `redlink`
app, winit, `redlink-input` or `redlink-ui`; `cargo xtask check` enforces it. The
test is not the dependency graph alone: both use the libraries' public APIs only, so those APIs must be good enough for
a short, readable snippet. An API that forces a workaround is a defect in the library.

### Order of the engine's modules

The simulation in `redlink-engine` is a chain of modules. Each may use the ones before it, never the ones after it:

```text
specials ─► level ─► actors ─► player ─► lights, switches, scroll, pushers ─► movers ─► activation ─► world
```

| Module | Holds |
| --- | --- |
| `specials` | What the number of a line or sector means. |
| `level` | The state of the map and its actors, the questions the others ask about it, such as whether a body fits, and the operations that change it. |
| `actors` | What monsters, missiles and effects do, and what the player's shots hit. |
| `player` | The player's body, movement, weapon, inventory and view. |
| `lights` | Sector light effects. |
| `switches` | Which switch textures are exchanged, and until when. |
| `scroll` | Which textures scroll, how far, and which floors carry what stands on them. |
| `pushers` | Wind, currents, and points that push or pull. |
| `movers` | Doors, floors, ceilings, lifts and elevators. |
| `activation` | What using, crossing or shooting a line does, teleports among it. |
| `world` | A level, its movers and its player together, advanced in tics, and the order of a world tic. |

When an earlier module has something to tell a later one, it leaves a record that the later one takes. A monster's hit
on the player and a line it crossed are such [events](../../crates/engine/src/level/runtime/events.rs).

Around the chain, `clock`, `compat`, `random`, `things`, `tic_command`, `cheats` and `finale` stand alone,
`intermission` uses `clock` and `finale`, and `automap` reads the `level`, `specials` and `things`.

Nothing checks this order automatically: Rust lets the modules of a crate use each other freely. Check the
`use crate::` lines when you review a change to these modules.

### Why the engine is one crate

`redlink-engine` stays one crate, as reviewed on 2026-12-21. Its size alone is no reason to split it:

* **No caller needs a part alone.** The app, the developer tools, the samples and `redlink-scene` all use the runtime
  level together with its rules.
* **The rules are operations of the level.** `actors` and `movers` add methods to `RuntimeLevel`, and Rust allows that
  only in the crate that defines the type.
* **What could move is small.** `finale`, `intermission`, `cheats` and `automap` have under 2,000 lines together.

Reopen the question when a caller needs level data without the simulation, or when scripting needs a small and stable
interface to it. The order above is where a split would start.

### Shared scene preparation

The app and developer tools call `redlink-scene` to derive mesh inputs from the loaded level
and prepare drawing data from textures, flats, sprites, palettes, and colormaps. The engine
owns gameplay state. The renderer consumes drawing data through its own types and stays
independent of the engine.

`redlink-render` also builds the CPU mesh, in `redlink_render::mesh`, as reviewed on 2026-12-21. That code needs only
`SceneBatch`, `SceneCluster`, `SurfaceKind` and one shading constant from the rest of the renderer, so it could become a
crate. No tool or CI job would gain from it today: the geometry report runs it without a GPU, and every build that has
the mesh also compiles `wgpu` for something else. Reopen the question when something must compile without `wgpu`. Such a
crate would keep one path to build a scene, and the indices that tie the scene to its upload.

Keep CPU mesh construction and artwork decoding callable separately. The geometry report needs
only the mesh, and app startup measures the stages separately. Callers own simulation time,
the current movers and lighting, camera selection, GPU upload timing and image output. A snapshot
can advance movers before drawing, while the app reuses frame buffers and changes palettes during
play. The renderer owns the conversion from map coordinates and viewing angles to a render camera.

### Reviewing the public library APIs

Use a complete caller task to judge an API. Reading a map, rendering a view, advancing a player
and activating a line exercise different parts of Redlink. For each, look for facts the caller
has to reconstruct, ordering mistakes the types permit, and errors the caller cannot report.
Import count alone says little about these costs. Use these caller workflows in
[API review](../rust-api-guidelines.md#caller-workflows).

* **Resources and level loading.** Use `ResourceStore::mount_iwad` for one base game and
  `mount_game` for ordered overrides. Use `load_map_with_status` for progress reports and
  `load_map` when no callback is needed.
* **Scene and camera.** Keep current heights, light levels and simulation time explicit.
  Use `CameraPose::from_map` and `Renderer::set_camera_pose` for a map viewpoint. Callers
  with renderer vectors can still use `set_camera`. Keep headless target selection and
  screenshot readback independent of the image encoder.
* **Errors.** Preserve typed causes through Rust's `std::error::Error` and provide useful
  `Display` messages. The offscreen example propagates `PlayerBody::spawn` failures with `?`.
* **Simulation.** Use `World::advance` as a reference when reviewing new public operations: one
  call preserves the ordering of movement, line activation and sector movers, and its result exposes
  messages and exit requests to the caller. Document time units, which world owns an actor ID,
  and what lookup returns after removal wherever clients can retain an ID. Keep reusable buffers
  on paths that run every frame.

## Startup and frame flow

1. The application turns arguments into a launch request. The startup loader asks `redlink-resources` to mount the WADs,
   resolve the selected map, and decode the content. [Launch request](command-line.md#decision) · [Resource loading
   sequence](resources.md#loading-sequence) · [Startup loader](../../crates/app/src/startup.rs)
2. The decoded map feeds the engine and renderer. `ResourceStore::load_map` decodes the map, its `MapData` and its wall
   textures; `RuntimeLevel::start_profile` turns the WAD's detected level into the compatibility profile;
   `RuntimeLevel::start` builds `RuntimeLevel` for gameplay from it and the `MapData`; the renderer builds `MapScene`
   for drawing. The renderer turns the scene and decoded resources into its upload format (`SceneAssets::decode`), and
   the app uploads them with `Renderer::upload_map_scene` when it opens a session. [Runtime ownership](player-movement.md#runtime-ownership-and-data-flow) · [CPU scene
   builder](../../crates/render/src/scene/mesh/mod.rs) · [Scene assets and
   upload](../../crates/render/src/scene_assets.rs)
3. The app's event loop maps winit events through its binding and routing adapter into `redlink-input` semantic actions
   and state. During an update, the app translates those values into engine `PlayerCommand`s and camera/session
   operations. On redraw, the session samples the HUD before advancing the runtime, then synchronizes the camera and
   world from the resulting state. It finishes the flash, menu, and screen sprite updates before the renderer draws and
   presents the frame. [App session](../../crates/app/src/session/mod.rs)
4. Visibility sampling is a return path across the same boundary. The renderer reports visible surface IDs. The app
   resolves them to level line indices and passes those to the engine automap. [Automap line
   mapping](automap.md#line-mapping)

### Shared map indices

The decoded map supplies the linedef, sector, and normalized subsector order used by the engine and renderer. Runtime
linedefs keep their decoded indices. Scene setup uses those indices to match scrolling actions to decoded sides. Plane
heights and light levels use decoded sector order. Visibility IDs refer to decoded linedefs or normalized subsectors.
BSP normalization may append synthetic subsectors while keeping the original indices stable.

The engine and renderer resolve the base sector from the same ordered segs. The renderer can override which sector
supplies a self-referencing plane. That override changes the drawn plane without changing the subsector its visibility
ID represents.

## Where to make a change

| Change | Start in | Details |
| --- | --- | --- |
| WAD lookup, overrides, and decoded records | `redlink-resources` | [Current resource implementation](resources.md#current-implementation) |
| Movement and collision | `redlink-engine::player` and `level` | [Collision contract](player-movement.md#collision-and-movement-contract) |
| Special definitions and decoding, activation, and sector behavior | `redlink-engine::specials`, `activation` and `movers` | [Typed special translation](line-specials.md#specials-translate-into-a-typed-semantic-model) · [Compatibility status](line-specials.md#compatibility-status) · [Sector movers](sector-movers.md) |
| Shared IWAD identity types and compatibility profiles | `redlink-definitions` | [Game content model](game-content.md) |
| Compatibility level of a WAD | `ResourceStore::compat_level` | [Compatibility profiles](line-specials.md#compatibility-profiles) |
| Game family from decoded map evidence | `redlink-engine::compatibility_for_map` | [Compatibility profiles](line-specials.md#compatibility-profiles) |
| Device-independent actions and camera input values | `redlink-input` | [Platform and rendering architecture](platform-rendering.md#current-scope) |
| Per-map encoding and action interpretation | `redlink-definitions::MapFormat` and `redlink-engine::specials` | [Map encoding and action dialect](line-specials.md#map-encoding-action-dialect-and-compatibility-profile) |
| CPU geometry and surface ownership | `redlink-render::mesh` | [Scene source](../../crates/render/src/scene/mesh/mod.rs) · [Height-dependent wall geometry](classic-rendering.md#decision-an-opening-relative-vertex-form) |
| GPU uploads, culling, shading, or presentation | `redlink-render` | [Renderer responsibilities](platform-rendering.md#responsibilities) · [Visibility and culling](visibility.md#decision) · [Palette and colormap shading](classic-rendering.md#decision-palette-indices-and-the-colormap-on-the-gpu) |
| Screen fonts, layout helpers, HUDs, the menu pages and the developer menu | `redlink-ui` | [Presentation UI ownership](presentation-ui.md) |
| Loading, intermission, finale and message line composition | `redlink` | [What moves to `redlink-ui`](presentation-ui.md#scope-and-migration) |
| Automap semantics, controls, or drawing | Engine, app, or renderer according to the responsibility | [Automap ownership](automap.md#ownership) · [Controls](automap.md#application-controls) · [Rendering](automap.md#rendering) |
| Physical bindings, input routing and capture, launch, window events, and crate adapters | `redlink` | [Launch options](command-line.md#initial-option-surface) · [Platform boundary](platform-rendering.md#dependency-direction) |
| Check sequence or source counts | `xtask` | [Required verification](../engineering-standards.md#required-verification) |

### Source entry points

- The [menu controller](../../crates/app/src/menu/mod.rs) owns navigation and settings. The [menu
  pages](../../crates/ui/src/menu/mod.rs) draw what it shows and find the row under the pointer, and the [developer
  menu](../../crates/app/src/menu/debug.rs) has its own controller.
- The [window loop](../../crates/app/src/window/mod.rs) dispatches events. [Window
  loading](../../crates/app/src/window/loading.rs) coordinates launch and map loads. [Session
  events](../../crates/app/src/window/session_events.rs) handle per-window input and drawing.
- The [session frame loop](../../crates/app/src/session/mod.rs) coordinates simulation and presentation. The
  [intermission adapter](../../crates/app/src/session/intermission.rs) advances the engine's intermission and loads the
  map it names, and [intermission UI](../../crates/app/src/session/intermission_ui.rs) builds its pages. [Game
  messages](../../crates/app/src/session/messages.rs) keeps the messages at the top of the view, and
  [cheats](../../crates/app/src/session/cheats.rs) applies the typed ones.
- The [runtime level](../../crates/engine/src/level/runtime/mod.rs) owns gameplay map state. Its child modules handle
  [map construction](../../crates/engine/src/level/runtime/map_data.rs), [starting
  state](../../crates/engine/src/level/runtime/parts.rs), [spatial
  queries](../../crates/engine/src/level/runtime/spatial.rs) over [cell
  grids](../../crates/engine/src/level/runtime/grid.rs) that return [line
  candidates](../../crates/engine/src/level/runtime/line_candidates.rs), the [node
  tree](../../crates/engine/src/level/runtime/bsp.rs), and
  [actor records](../../crates/engine/src/level/runtime/actor/mod.rs) with their
  [storage](../../crates/engine/src/level/runtime/actor/arena.rs).
- The [actor rules](../../crates/engine/src/actors/mod.rs) move actors, run their states and deal damage.
  They change the level through its operations, not its fields, and leave hits, crossed lines and boss deaths in the
  tic's [events](../../crates/engine/src/level/runtime/events.rs) for the movers and the player.
- The [position queries](../../crates/engine/src/level/position.rs) say whether a player or monster fits somewhere, and
  the [actor traces](../../crates/engine/src/level/actor_trace.rs) which body a shot or missile meets.
- The [specials](../../crates/engine/src/specials/mod.rs) say what a line or sector number means, and the
  [movers](../../crates/engine/src/movers/mod.rs) carry it out. [One world
  tic](../../crates/engine/src/world/world_tic.rs) lists everything that happens in a tic, in order, and
  [activation](../../crates/engine/src/activation/mod.rs) runs what a line does. The other files are in the
  lists of [line specials](line-specials.md#source-files) and [sector movers](sector-movers.md#source-files).
- The [map exit routes](../../crates/engine/src/level/exit.rs) name the map and finale that follow an exit; the app
  tells them which maps the loaded archives hold.
- The [intermission](../../crates/engine/src/intermission/mod.rs) and [finale](../../crates/engine/src/finale/mod.rs)
  run every stage between two levels in tics and say which page shows.
- The [player body](../../crates/engine/src/player/mod.rs) owns the player's state. Its child modules handle
  [movement](../../crates/engine/src/player/movement.rs), moves in [collision
  substeps](../../crates/engine/src/player/substep.rs) or with [classic wall
  sliding](../../crates/engine/src/player/slide.rs), the [view](../../crates/engine/src/player/view.rs),
  [damage](../../crates/engine/src/player/damage.rs), [inventory](../../crates/engine/src/player/inventory.rs),
  [powers](../../crates/engine/src/player/powers.rs), [keys](../../crates/engine/src/player/keys.rs) and
  [contacts](../../crates/engine/src/player/interactions.rs) with pickups and crossed lines.
- The renderer separates [surface lifecycle](../../crates/render/src/surface.rs) from [frame drawing and
  presentation](../../crates/render/src/frame.rs), [graphics API capabilities](../../crates/render/src/backend.rs),
  [view size and field of view](../../crates/render/src/view.rs) and the [uploaded
  scene](../../crates/render/src/scene/mod.rs).
- Scene building separates [polygons](../../crates/render/src/scene/mesh/polygon.rs), [BSP
  repair](../../crates/render/src/scene/mesh/partitions.rs), [leaf planes](../../crates/render/src/scene/mesh/leaves.rs),
  [walls](../../crates/render/src/scene/mesh/walls.rs) and [floors and
  ceilings](../../crates/render/src/scene/mesh/planes/mod.rs).
- Resources separates [mounting and lookup](../../crates/resources/src/store.rs) from [map
  decoding](../../crates/resources/src/map/decode.rs) and [map titles](../../crates/resources/src/map_titles.rs).
- Resource graphics separates [picture decoding](../../crates/resources/src/graphics/picture.rs), [palettes and
  colormaps](../../crates/resources/src/graphics/palette.rs), [flats](../../crates/resources/src/graphics/flats.rs), and
  [wall textures](../../crates/resources/src/graphics/walls.rs).

## Headless entry points

Which check proves what is in [Verification methodology](../verification.md).

The resources and engine tests exercise decoding and simulation without a window. Run `cargo test -p redlink-render
scene::mesh` for CPU scene tests. The `redlink dev iwad`, `dev map-geometry`, `dev actor-sim`, `dev gpu` and
`dev snapshot` tools inspect resources, CPU scene geometry, actor simulation, adapters and one rendered view, and
`dev view-coverage` checks sample views of whole maps for uncovered pixels
([reference](../developer-tools/tools.md)). Renderer tests
can also exercise pipelines when a GPU adapter is available. [GPU
validation](platform-rendering.md#gpu-validation-in-tests) · [Compatibility evidence
standard](../compatibility/status.md#evidence-standard)
