# Changelog

## Unreleased

- Split the largest Rust modules along gameplay, window, rendering, and
  resource boundaries while preserving public interfaces and behavior.

- Connect normal and secret exits to Doom I and Doom II campaign routing,
  mounted-resource map transitions, viewport-scaled intermission stages using
  original IWAD art, fonts and patches, finale breaks, and carried resources.

- Give each IWAD profile its own campaign layout, so Freedoom Phase 2 MAP01
  routes to MAP02 and uses the `INTERPIC` intermission background; clear the
  previous frame at exit, then keep the intermission page visible until the
  next map is ready.

- Cover all six classic card and skull pickups and color-locked doors through
  player movement, including missing keys, pickup reach, feedback, and key
  retention after teleport.

- Verify player teleports 39 and 97 across multiple tagged destinations,
  blocked and undersized destinations, repeatable activation, and the
  18-tic movement hold.

- Add player and dynamic-actor health and damage, timed sector hazards with
  suit and armor protection, and damaging classic floor and ceiling crushers.
  Crushers deal 10 damage every four classic tics. Type 11 sectors request a
  normal level exit at 10 health or less. Partial suit leakage uses a
  deterministic one-in-51 approximation pending shared gameplay randomness.

- Lock gameplay and camera input on player death, center the view pitch, and
  lower the rendered eye toward the floor at Doom's original rate.

- Restart the current level in memory when Use is pressed after death, restoring
  level, player, mover, and automap state without rereading WAD resources.

- Give dynamic runtime actors generation-checked identities and an engine-owned
  lifecycle separate from immutable map things.

- Extend body position queries with actor overlap, drop-off floors, contacted
  linedefs and all-linedef crossing traces.

- Include dynamic actor bodies in player movement and sector-mover clearance,
  carry grounded actors with moving floors, and expose ordered 3D actor traces.

- Show live native startup stages in the loading window title while the map
  and game assets are prepared.

- Log each live startup stage at INFO level through the console diagnostics.

- Retain original map-group lump bytes with decoded maps through runtime
  ownership, preserving source fields for future format features.

- Document resource selection through map decoding, runtime ownership and
  renderer upload as one end-to-end startup pipeline.

- Keep startup running when a wall picture cannot be decoded by rendering an
  opaque diagnostic checker texture with no wall holes.

- Define mover slot ownership independently of zero-tag targeting.

- Give sector mover steps a narrow interface for occupant clearance and
  floor movement.

- Separate player contact handling for pickups and crossed lines from the
  motion integrator.

- Share BSP subsector base sector lookup between runtime and scene
  construction, and use explicit source indices for wall scrolling.

- Centralize gameplay update order in the engine's player step.

- Name the session stages for HUD sampling, gameplay advancement, world
  rendering data, and screen overlays.

- Run geometry inspection through the shared CPU scene build and stop
  before player spawn and presentation asset preparation.

- Separate keyboard routing decisions from window and session effects.

- Extract gameplay input state and relative mouse look into the
  `redlink-input` crate.

- Resolve loading-screen map titles in resources, with classic fallbacks
  stored in the shared definitions crate.

- Share IWAD identity and compatibility profile definitions through the new
  `redlink-definitions` crate.

- Document the relationship between IWAD profiles, game editions, map
  encodings, action dialects, and compatibility levels.

- Define compatibility-note vocabulary for vanilla, limit-removing, Boom, MBF,
  MBF21 and ID24 claims, and distinguish feature labels from complevel IDs.

- Model Vanilla, Boom, MBF, MBF21 and ID24 as named compatibility standards,
  default action rules to vanilla Doom 1.9, and reject MBF, MBF21 and ID24
  runtime profiles until their action parameters are configured. Vanilla rules
  never impose classic map limits.

- Distinguish each map's record encoding from its game action rules, retain
  UDMF namespaces, and reject map encodings or game families without action
  parameters instead of silently ignoring their specials.

- Detect Ultimate Doom, Doom shareware, and Freedoom with IWAD adapters.
  Require a recognized IWAD at startup and log identification at DEBUG level.

- Declare episode-title picture availability in each IWAD adapter so menus
  only request episode art expected for the selected edition.

- Add Doom-style episode and skill selection, Nightmare confirmation, and
  loading of the selected episode's first map with classic skill rules on
  native builds, plus an experimental, untested WebAssembly path.
- Match classic menu patch placement and skull selection; wrap prompts and
  use consistent pointer hover and click selection.
- Use viewport-sized screen UI coordinates across the full window, preserving
  Doom artwork proportions while expanding layouts to the surface aspect ratio.
- Grow the screen-image atlas for larger UI compositions and keep loading if
  optional artwork exceeds the device texture limit.
- Add `--dev-loading-screen-min-seconds` to keep short native loads visible
  while the loader continues running.
- Render the native loading screen with a viewport-wide tiled WAD flat, mounted
  art, and resource-backed map metadata; share a UI builder for pictures, text,
  and animated entities across loading screens, menus, and overlays. Keep
  built-in map titles in a separate data file, with mounted metadata taking
  precedence.
- Mark the WebAssembly browser build experimental and remove it from the
  `v1.0.0` release target requirements.
- Use direct patch pictures for map wall names without `TEXTUREx` definitions.
- Decode PNG pictures with an explicitly selected palette per resource context.
- Fit the browser render target to the device limits on high-DPI displays.
- Retry browser graphics startup with WebGL2 after a WebGPU startup error.
- Render the IWAD status bar with uniformly scaled narrow-screen layout,
  correctly colored keys, carried and maximum ammo values, and a measured
  mini HUD with red health/armor and small yellow current ammo values; select
  the IWAD border flat at runtime.
- Document measured-artwork layout and overlap checks for custom screen UI.

## v0.4.0

Released on 2026-12-05.

### Features

- Render and animate classic Doom map decorations and pickups.
- Collect supported health, armor, ammunition, keys and nonweapon power-ups.
- Make solid decorations block player movement.
- Add pause and developer menus.

### Fixed bugs

- Fix floor and ceiling gaps around self-referencing linedefs.
- Bound thin BSP strips by their authored end walls to fix additional plane gaps.
- Correct virtual-screen coordinates.

### Architecture

- Retain decoded map data through runtime ownership for future features.
- Add a crate-upgrade guide and Doom WAD inspection tooling.

### Known limitations

- Map rendering still has gaps. Monsters, combat, weapons and campaign
  progression remain unfinished.

## v0.3.0

Released on 2026-12-03.

### Features

- Decoded all 139 defined vanilla Doom linedef specials. Implemented the core
  behavior for 120 through player crossing, use and continuous-effect paths.
- Added player-triggered doors, plane movement, stairs, donuts, lights and
  player teleportation.
- Rendered live floor and texture transfers. Added continuous wall scrolling.
- Added IWAD-font HUD overlays.
  - Currently, they are used for a frame rate display and a noclip state indicator.

### Fixed bugs

- Corrected missing two-sided step flats, tall wall-patch post offsets and BSP
  partitions that did not follow authored linedefs.

### Architecture

- **Migrated the desktop window and input layer from SDL3 to winit.**
- Moved player, level, linedef-action and scene-mesh responsibilities into
  focused engine and renderer modules.

### Known limitations

- Weapon tracing does not yet supply hits to vanilla shooting specials 24, 46
  and 47.
- Exit specials 11, 51, 52 and 124 record a route.
  Map transitions and intermission are pending.
- Monster activation and placement for monster-only teleport specials 125 and
  126 are not implemented. Telefragging and sounds are unsupported.
- Damage-dealing crushers await actor damage and death behavior.
- Software-renderer pixel equivalence remains untested.

## v0.2.0

Released on 2026-12-03.

**New license: GNU General Public License v3.0 only (`GPL-3.0-only`).** Verified
with `cargo deny check licenses`. The change resolves a license incompatibility
between GPL-2.0-only and the Apache-2.0 dependencies in the current build.

### Features

- Skip scene geometry outside the camera frustum using map-cell clusters and
  use a separate draw pipeline for fully opaque materials.
- Decode each wall patch once in parallel, then compose and cache wall textures
  as they are requested. Sample automap visibility at most once per classic tic.
- Fade the sky into edge colors when looking far up or down. Keep the sky's
  scale fixed when the camera field of view changes.
- Expand `--frame-stats` with startup timings, scene counts and a warning when
  the display refresh rate may cap frame measurements.

### Architecture

- Split startup, input, and per-frame work into focused modules. Add dependency
  policy checks and focused mutation testing to release validation.

## v0.1.0

Released on 2026-11-30.

Technical-alpha milestone advancing Redlink from collision-constrained map
viewing to an interactive classic-map slice with doors, animated materials and
lighting, an automap and expanded GPU diagnostics.

### Features

- Added a typed Doom and Boom compatibility-rule layer for classic linedef and
  sector specials, including tags, trigger modes and actor permissions.
- Added the use action, fixed-step manual and switch-activated doors, live
  sector ceilings, switch texture changes and classic animated sector light
  effects. Implemented door paths include classic and Boom generalized doors.
- Added classic palette-indexed `COLORMAP` lighting with sector levels, wall
  contrast and distance falloff, plus live light updates from sector effects.
- Added partial classic sky rendering, two-sided masked middle textures,
  animated flats and wall textures, and switch textures. Boom `ANIMATED` and
  `SWITCHES` lumps replace the built-in definitions under Boom rules.
- Added a full-screen automap with classic line colours, panning, zooming, a
  grid, classic mark digits and line discovery from asynchronously sampled GPU
  surface visibility.
- Added a 4:3-corrected virtual-screen pipeline for paletted graphics and a GPU
  smoke test that constructs every renderer pipeline.
- Added `--inspect-gpu` adapter and driver reporting and `--frame-stats`
  frame-time percentiles with GPU pass timing where timestamp queries are
  available.
- Added Linux GL surface creation for Wayland and Xlib display connections,
  alongside the existing Vulkan path.

### Fixed bugs

- Corrected BSP side selection, mirrored strafing and back-side wall textures;
  restored the classic eye height and last player-one start selection.
- Improved collision response around segment ends, concave corners, ledges and
  exact-width gaps, with stable nearest-blocker and floor/ceiling constraints.
- Recovered valid planes with repeated boundary vertices and allowed
  mixed-sector subsectors using the first seg's sector, so every Freedoom 0.13
  map builds a scene in the recorded headless survey.
- Kept enclosing flat and sprite marker ranges active across nested numbered
  ranges and corrected classic flat numbering used for animation phase.
- Made scene BSP traversal iterative and cycle-bounded so malformed node graphs
  cannot overflow the process stack.
- Corrected signed tag matching, occupant handling at a door's destination,
  and the actor permission for gun-activated door special 46.
- Corrected sky row mapping and several sky-sector clipping cases, and hardened
  Boom animation and switch definitions against malformed or excessive data.
- Restored mouse capture after focus returns and prevented an unpresentable or
  suspended surface from making the application loop spin without pacing.

### Architecture

- Separated decoded special numbers, compatibility translation and engine
  actions so simulation consumes typed behavior rather than format-specific
  numeric policy.
- Kept sector motion and lighting in engine-owned runtime state while GPU
  storage tables update plane heights, material selection and light levels
  without rebuilding scene geometry.
- Added opaque surface identifiers and asynchronous GPU readback so visibility
  can inform engine automap state without transferring gameplay ownership to
  the renderer.
- Added reproducible compatibility-claim requirements, map-corpus findings,
  workspace source statistics and a repository-local revision LOC-diff tool.

### Contributions

- [#1](https://github.com/RedlinkRider/Redlink/pull/1) by `budavarimark`
  corrected BSP orientation, player movement and map/resource edge cases.
- [#2](https://github.com/RedlinkRider/Redlink/pull/2) by `budavarimark`
  added the classic and Boom rendering-compatibility work for sector lights,
  skies, masked textures, animations and switches.

### Known limitations

- Line and sector specials are only partially implemented: doors and animated
  sector lights work, while lifts, crushers, stairs, teleports, damaging
  sectors, secrets and most non-door actions remain absent.
- Classic rendering remains partial. Weapon flashes, palette effects, dynamic
  sky regrouping and reference-image validation are outstanding, and GPU
  visibility sampling does not yet cull scene rendering.
- Distribution targets, backend support guarantees, configuration, saves,
  menus and release packaging remain undefined.

## v0.0.2

Released on 2026-11-29.

Private technical milestone establishing engine-owned classic map geometry and
the first collision-constrained player movement slice.

### Features

- Added exact engine-owned subsector geometry and BSP traversal primitives,
  including reconstruction of bounded subsector planes from classic map data.
- Added a player collision body with step, opening, ledge, corner and diagonal
  wall handling, plus grounded movement, friction, acceleration and a speed
  cap.
- Added normal collision-constrained play movement while retaining `--noclip`
  as an explicit developer mode.

### Fixed bugs

- Replaced provisional BSP plane reconstruction that could introduce fake void
  slabs with bounded subsector geometry derived from the map's BSP and segs.

### Architecture

- Established an engine map runtime boundary between validated map resources,
  mutable sector state, position queries and renderer scene conversion.
- Documented the player-movement model, camera conversion constraints and the
  current map-compatibility findings.

### Known limitations

- This remains an early map-viewing and movement slice, not a playable Doom
  implementation or compatibility guarantee. It has no visibility/culling,
  actor simulation, things, sprites, combat, sector specials or complete
  rendering effects.

## v0.0.1

Released on 2026-11-29.

Private technical milestone establishing Redlink's first end-to-end WAD loading
and hardware-rendered map-viewing proof of concept.

### Features

- Added a `clap`-based launch interface with familiar Doom-style IWAD, PWAD,
  warp and diagnostic options, including resource inspection.
- Added ordered IWAD/PWAD mounting, override-aware map loading, classic graphics
  decoding and cross-WAD wall-texture composition.
- Added SDL3 windowing and input with wgpu title-image and provisional textured
  map rendering.
- Added a noclip first-person camera and provisional wall, floor and ceiling
  geometry.

### Fixed bugs

None yet; initial release.

### Architecture

- Established separate application, engine, renderer and resource boundaries,
  backed by workspace-wide formatting, testing, linting and build checks.
- Restricted Redlink-owned unsafe code to one audited, lifetime-bound
  SDL3-to-wgpu surface bridge.
- Added architecture standards and a persistent map-compatibility record.

### Known limitations

- This is not a playable Doom implementation or a compatibility guarantee.
  Geometry has missing triangles and poor large-map performance, and no Redlink
  BSP, visibility or culling algorithm has been established.
