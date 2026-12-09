# Changelog

## Unreleased

### Features

- Load the fourth episode-title picture for Freedoom Phase 1.
- Activate `--renderer` to request Vulkan, GL, Direct3D 12 or Metal where
  available. The default, `auto`, leaves backend selection to wgpu.
- Activate `--no-monsters` to suppress classic monster spawning across level
  restarts and campaign transitions.
- Add the developer-only `--inspect-actor-sim TICS` report of actor states
  and movement over headless world tics.
- Select Doom player starts by player slot, preserving the selected slot on
  death restart.
- Spawn classic Doom monsters as dynamic collision actors with health and
  render them in their current state, animating their idle frames, using the
  appropriate directional rotation. Map angles round down to multiples of
  45 degrees, as in classic Doom. Monsters wake when they see the player
  or hear them shoot, and chase them with classic movement, opening manual
  doors in their way and stalling at locked ones, drawn smoothly between tics. Zombiemen and shotgun guys shoot the player;
  imps claw and throw fireballs. Fireballs and muzzle flashes are drawn at
  full brightness.
- Show the pistol in the player's view, raising it at level start and
  lowering it on death. Holding attack fires it with its classic timing,
  using bullets and showing the muzzle flash. Bullets aim up or down at the
  monster ahead, damage the first one they reach and trigger shootable
  switches and doors. Hits knock monsters and the player back by their
  classic weight, and corpses may slide off ledges. Hurt monsters flinch by their
  classic pain chance, shoot back at once and wake up against the player. Killed monsters play
  their death or, from a big enough hit, gib animation and leave corpses
  that can be walked over. The intermission shows the kill percentage.
  Bullets leave rising puffs on walls and blood on what they hit. Monster
  bullets open the doors that monsters may shoot open. Monsters hurt by
  other monsters fight back, sparing their own kind's fireballs. Monsters,
  and corpses knocked across, take teleporters, including the monster-only
  ones, unless something stands at the destination, and trigger the
  walk-over door and lift lines classic monsters may. Killed zombiemen
  drop a clip holding half the ammo of a placed one.

### Fixed bugs

- Hide multiplayer-only things, such as E1M1's extra weapons and ammunition,
  in single player.
- Correct monster sprite rotation selection and mirror paired side views.

### Architecture

- Define classic Doom actors as data with DECORATE-style states and the
  original action functions, spawn Doom monsters from them, and add a
  glossary of source and community terms.
- Advance actor states on the 35 Hz world tic, with gameplay randomness from
  one seeded `fastrand` stream per level.
- Add classic line of sight using the map's REJECT table.
- Choose one classic 35 Hz world tic for movers and actors, and a seeded
  `fastrand` 0–255 generator for gameplay randomness. Sector movers now run
  on that tic instead of 70 Hz, and frame times that add up to an exact tic
  boundary no longer lose a tic.
- Separate initial session assembly and renderer upload from the app frame loop.
- Move debug-menu presentation and hit testing into `redlink-ui`; keep app
  input and gameplay action translation in `redlink`.
- Generate independently authored fallback labels from skill and episode
  numbers instead of transcribing text from proprietary menu artwork.
- Use independently authored generic menu fallbacks when game artwork is
  unavailable, rather than transcribing labels from proprietary assets.
- Keep independently authored menu confirmation and unavailable-episode
  prompts while preserving shareware episode gating.
- Establish `redlink-ui` for WAD-backed screen fonts and reusable screen
  composition, and document its boundary from app, engine, resources, and renderer.
- Name episode and numbered-map progression with `MapNamingScheme` and move
  map progression helpers into `map_progression`.
- Record visibility and culling requirements and choose GPU
  hierarchical-depth occlusion over map-cell clusters, gated by measurement,
  as the initial culling direction.
- Add GPU frustum culling with indirect draws behind the developer-only
  `--dev-gpu-culling` option; CPU culling stays the default until it is
  measured faster.
- Add two-phase GPU occlusion culling against hierarchical depth behind the
  developer-only `--dev-gpu-occlusion` option; it is not yet faster.

### Features

- Show timed Doom gameplay messages for collected keys and pickups, failed
  locked-door uses, and retain the complete pickup, door, and cheat message
  catalog for later features.
- Add the `IDCLEV##` level warp for episodic Doom and numbered campaigns,
  show a centered target-map loading message, and safely ignore unavailable
  maps.

### Fixed bugs

- Stop warning that `--skill` is not implemented; it already selects the
  starting skill.
- Ignore teleport destinations that are not placed on the current skill;
  teleporters could send the player to an easy-only or hard-only spot.
- Reset player inventory and keys when using `IDCLEV##`; normal campaign
  progression still carries them between maps.
- Draw the floor and ceiling of maps without BSP nodes, whose only
  subsector covers the whole map.
- Keep things drawn up to the edge of the view while the status bar or a
  smaller view size is shown; they were culled early at the sides.
- Keep the full-screen view's scale while the status bar or a smaller view
  size is shown, cropping the view instead of shrinking the scene into it.
- Draw the world 1.2× taller, as on the original's 4:3 screen, with a 90°
  horizontal view at 4:3 that widens on wider screens; walls and things
  looked squat beside the status bar and weapon.

## v0.5.0

Released on 2026-12-07.

### Features

- Add Doom episode and skill selection, Nightmare confirmation, and classic
  menus with keyboard and pointer input.
- Render the IWAD status bar and a compact HUD with health, armor, keys, and
  ammunition values.
- Scale screen layouts across the viewport while preserving Doom artwork.
- Build loading screens and menus from mounted WAD art and map metadata.
- Show native startup progress and allow short loads to remain visible.
- Route Doom I and Doom II exits through campaigns, intermissions, and finales.
- Preserve carried resources across mounted map transitions.
- Route Freedoom Phase 2 MAP01 to MAP02 with its `INTERPIC` background.
- Support classic keys, locked doors, pickups, and player teleports.
- Include dynamic actor bodies in movement and sector-mover clearance.
- Add health, damage, timed hazards, and crushers.
- Apply Doom death behavior and in-memory level restart.
- Decode PNG pictures with resource palettes and use direct patch wall textures.
- Recognize Ultimate Doom, Doom shareware, and Freedoom IWADs at startup.
- Add an experimental browser launcher with WebGPU and WebGL2 fallback.

### Fixed bugs

- Keep startup running when wall art is invalid or optional artwork exceeds
  device texture limits.
- Fit browser rendering to high-DPI limits and retry with WebGL2 after failure.

### Architecture

- Split app, engine, renderer, and resource code into focused modules.
- Extract input and shared IWAD definitions into workspace crates.
- Name Vanilla, Boom, MBF, MBF21, and ID24 compatibility standards.
- Separate map encodings from game rules and retain UDMF namespaces.
- Default to Doom 1.9 rules without classic map limits.
- Reject unsupported encodings and unconfigured compatibility profiles.
- Separate dynamic actor identity and lifecycle from map things.
- Define clear boundaries for input, player contacts, motion, and movers.

### Known limitations

- The WebAssembly browser build is experimental and untested; it is outside
  the `v1.0.0` release target requirements.
- Partial radiation-suit leakage uses a deterministic one-in-51 approximation
  pending shared gameplay randomness.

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
