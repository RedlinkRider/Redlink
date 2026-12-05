# Working TODO

This is Redlink's mutable development queue. Add, remove, reorder, split and
expand items whenever implementation evidence changes the useful next steps.
It is not a release plan, compatibility promise or permanent record.

Keep near-term items concrete. Keep distant items coarse until their
prerequisites and architecture are understood. Completed items should normally
be removed; significant completed work belongs in Git history and should be
summarized in the changelog according to its [policy](changelog-policy.md).

## Now: dependable map rendering

- [ ] **Blocker before advanced features:** render original 1993–1997 Doom
  levels without wall or plane holes. Prioritize a broad variety of vanilla
  maps within Doom's seg limits. Find and fix the systemic causes in level
  assembly and rendering, then verify the fixes across a representative
  vanilla map corpus with durable coverage checks. Do not advance to modern
  features while these original levels still have holes.
- [ ] Add deterministic regression fixtures for wall and plane geometry.
  - [ ] Closed subsector seg chain.
  - [ ] Open subsector reconstructed from BSP and seg half-planes.
  - [ ] Texture offsets and upper/lower pegging.
  - [ ] Rejection of genuinely unbounded leaves without void slabs.
- [ ] Investigate and fix remaining missing floor or ceiling triangles using
  the headless geometry diagnostic before changing the reconstruction again.
- [ ] Investigate XNOD BSP rejections in mods: in one tested map, 14,426
  single-seg leaves collapse to zero-area cells before seg clipping. Compare
  source node paths with Redlink's reconstruction, then preserve renderable
  cells or document genuinely degenerate ones.
  - [ ] Compatibility question: should a map count as compatible when these
    collapsed leaves are skipped, or must every leaf produce a nonzero plane?
- [ ] Investigate whether map titles being in txt is helpful.
- [ ] Decide the initial visibility/culling approach.
  - [ ] Record requirements from classic and large modern maps.
    Geometry not scaling with pixels is about 1.1 ms of Ancient Aliens
    MAP29's 2.28 ms main pass and 0.3 ms on 1024cla2 MAP25 (see
    platform-rendering-architecture).
  - [ ] Compare use of loaded WAD nodes with engine-owned spatial structures.
    Frustum culling uses engine-owned map-cell clusters; occlusion culling
    (WAD nodes or otherwise) is still open.
  - [ ] Document the selected ownership and dependency boundaries.
- [ ] Make the sky cheaper to shade: it is about half of Ancient Aliens
  MAP29's main pass when culling leaves about 5% of its geometry (see
  platform-rendering-architecture). Find whether the angle maths, the
  texture reads or the edge fade cost most, then retry drawing the sky
  last (Git stash "sky-last ordering (unproven)"); measure only on an
  otherwise idle machine, with no input reaching the test window.
- [ ] Cull geometry hidden behind nearer walls; decide between the WAD's BSP
  nodes and engine-owned structures. Helps indoor maps more than vast ones.
- [ ] Re-measure the depth pre-pass once culling cuts the geometry drawn; it
  lost on Ancient Aliens MAP29 by doubling geometry work (see
  platform-rendering-architecture).
- [ ] Do not abort startup when one picture cannot be decoded; skip it
  (FrozenT.wad's PNG `SKY1`).
- [ ] Decode PNG pictures; likely needs a new dependency, so get the owner's
  approval first.
- [ ] Propose upstream to the third-party `crustywad` crate the decoder
  improvement identified during the texture-loading work; needs the owner's
  permission.
- [ ] Find where the GL backend's remaining 1.4–1.8 times longer frames go
  (Freedoom 2 MAP01, Intel UHD Tiger Lake GT1, vsync forced off with
  `vblank_mode=0`), with a GPU profiler since GL has no pass timings. The
  earlier 2.7 times was GL waiting for the display refresh.
- [ ] Apply the weapon-flash light bonus and the invulnerability and
  radiation-suit palettes.
- [ ] Replace the pickup tint approximation with Doom's bonus PLAYPAL palette.
- [ ] Establish renderer performance budgets and aggressively optimize scene
  construction, culling, batching and uploads against representative maps;
  avoid legacy source-port bottlenecks rather than preserving them for
  compatibility.

## Next: playable vertical slice

- [ ] Add a headless runtime mode that can load and run the engine without
  creating a rendering window.
- [ ] Show a loading screen as soon as the window is available, with visible
  progress or status while a map is being parsed and loaded.
- [ ] Finalize and document the complete map-loading pipeline, from resource
  selection through parsed map data to runtime ownership.
- [ ] Audit every parse-to-runtime boundary so every parsed map field remains
  retained, including fields with no current consumer; add a feature TODO at
  the code that leaves each retained field unused.
- [ ] Decide and document the simulation tick model before actors arrive:
  whether actors run on the fixed mover step with durations defined in
  classic tics and converted at the data boundary, whether the player moves
  from elapsed time onto the same step for classic thrust, friction and bob,
  and how classic random-number behavior is reproduced.
- [ ] Add a generated or freely licensed end-to-end traversal map covering
  equal-height portals, 24/25-unit steps, low openings, ledges, diagonal walls,
  corners and narrow corridors.
- [ ] Validate traversal manually and with recorded diagnostics across a broader
  contributor-supplied Doom/Doom II and freely licensed map corpus.
- [ ] Select the appropriate player-start thing for the current game and player
  context rather than assuming player one.
- [ ] Add camera interpolation and view bob without changing the collision body.
- [ ] Filter engine-owned map things by skill level and
  single-player/multiplayer flags once the resource model exposes those
  source flags.
- [ ] Verify apparent world-sprite ground sinking against Doom's spawn origin,
  lump top offsets and floor clipping; fix the general placement or clipping
  path without per-item Z nudges or changing source sprite coordinates.
- [ ] Extend position queries with actor collision, drop-off information and
  crossed/contacted lines for pickups and triggers.
- [ ] Define runtime object lifecycle and identity for dynamic actors; current
  map-order thing identities are static level references only.
- [ ] Implement actor collision and stable runtime actor identity so player
  movement, movers and hitscan attacks can query every occupant.
- [ ] Add definitions for monsters and dynamic actors, then select their
  directional frames. The four remaining miscellaneous IDs are weapon pickups.
- [ ] Connect stored power-up timers to their gameplay and presentation
  effects, including damage protection, berserk melee strength, invisibility,
  radiation protection, light amplification, automap behavior and MegaSphere
  game-mode filtering.
- [ ] Add a pickup notification system for item names and acquired amounts;
  the brief screen flash is only pickup feedback, not a notification.
- [ ] Complete the classic main-menu entries and their submenus; the current
  pause and developer menus provide navigation and basic actions, while
  new-game, options, load, save and help actions are not implemented.
- [ ] Render the player's weapon and its weapon states.
- [ ] Implement one coherent combat slice:
  - [ ] one weapon;
  - [ ] one monster;
  - [ ] attacks, damage and death;
  - [ ] one pickup; and
  - [ ] positional sound effects.
- [ ] Connect weapon input to hitscan tracing and the engine's shot-action
  entry point. Test actions 24, 46 and 47 in a playable map, including switch
  feedback and the monster-attack exception for 46.
- [ ] Exercise all six card and skull pickups and all six color-locked doors
  (26–28, 32–34) in gameplay. Cover either card or skull opening each color,
  missing keys, pickup reach, inventory retention after teleport, and feedback.
- [ ] Test player teleports 39 and 97 in maps with multiple tagged destinations,
  blocked or undersized destinations, front and back crossings, one-shot and
  repeatable behavior, and the 18-tic movement hold. Monster-only teleports
  125 and 126 await actor simulation.
- [ ] Add player health and actor damage, then test sector damage, protection,
  damage intervals, death, and damaging floor and ceiling crushers against
  living and dead occupants.
- [ ] Connect normal and secret exit requests (11, 51, 52, 124) to map
  transitions, and test the completed route in a campaign.
- [ ] Run an end-to-end linedef action map that exercises floors, lifts,
  stairs, donuts, ceilings, lights, scrolling, keys, teleports, shot actions,
  crushers and exits through player controls. Compare observed behavior with
  the [action reference](linedef-action-reference.md).
- [ ] Tabulate Boom and MBF numbered extended specials (85, 142 onwards) and
  MBF21 additions in the semantic special model.
- [ ] Select the compatibility profile from a `-complevel` option, a
  `COMPLVL` lump, UMAPINFO or IWAD identification, instead of the fixed
  default.
- [ ] Verify door motion and pegging visually against a rendered oracle.
- [ ] Implement sector damage, secrets and the timed sector doors (types 10
  and 14).

## Next: movement and visual polish

- [ ] Investigate ledges players cannot get over and calibrate movement speed
  against reference implementations.
- [ ] Add an always-run option and verify normal and running speed values
  against reference implementations.
- [ ] Stop moving platforms from vibrating while in motion.
- [ ] Prevent the sky from duplicating or mirroring at the screen edges.
- [ ] Add a vertical-center-look option that disables vertical mouse movement
  when enabled.

## Later: platform support

- [ ] Re-think threading before attempting to make the experimental
  `wasm32-unknown-unknown` browser build work. The current threading model is
  incompatible with the browser target; design and verify a browser worker or
  executor approach before restoring WebAssembly as a supported target.

## Later: classic Doom completeness

Expand these into smaller tasks only as their prerequisites become active.

- [ ] Classic actor states, monsters, weapons, pickups and projectiles.
- [ ] Derive the classic state and object tables as data, recording their
  provenance from id Software's released GPL-2.0 source.
- [ ] Linedef and sector specials, movers, triggers and secrets.
- [ ] Sound propagation, positional audio, music and volume controls.
- [ ] Status bar and HUD messages.
- [ ] Automap: cheat things display, mark messages, and a comparison of GPU
  line mapping with classic marking, per
  [Automap architecture](automap-architecture.md).
- [ ] Classic cheat codes.
- [ ] Intermission screen, finale and campaign progression.
- [ ] Configuration persistence and input binding.
- [ ] Implement compatibility with notable engine bugs:
  - [ ] ghost monsters;
  - [ ] invulnerability colormap bug;
  - [ ] lost soul limit;
  - [ ] any other later proven to be matter of interest.
- [ ] Make the field of view configurable: degrees horizontal at 4:3
  (default 90) and a widescreen mode, either Hor+ (today's fixed 75° vertical
  view), a fixed 90° horizontal view as in the original, or a 4:3 pillarbox.
  Consider an optional classic-aspect mode that reproduces the original's
  1.2× vertical stretch from non-square pixels.
- [ ] Versioned, validated save and load support.
- [ ] Activate reserved CLI options as their owning systems are implemented.
- [ ] Maintain a licensed compatibility corpus with layer-specific results.
- [ ] Complete documented Doom and Doom II campaign smoke checks using
  contributor-supplied IWADs.
- [ ] Serious efforts at optimization, in the future, are going to be necessary.

## Later: distribution

- [ ] Choose supported native targets and graphics backends.
  - [ ] Evaluate Windows x86_64 with MSVC (`x86_64-pc-windows-msvc`).
  - [ ] Evaluate macOS Apple Silicon and Intel
    (`aarch64-apple-darwin` and `x86_64-apple-darwin`), potentially as a
    universal app.
  - [ ] Evaluate Linux ARM64 (`aarch64-unknown-linux-gnu`).
  - [ ] Evaluate Android ARM64 (`aarch64-linux-android`), a Rust Tier 2 target
    that would need mobile lifecycle, touch controls, and app packaging.
- [ ] Add CI and reproducible release builds for the supported matrix.
- [ ] Define platform paths for configuration, saves, logs and resources.
- [ ] Audit distributed dependencies, assets, licenses and notices.
- [ ] Test installation and startup failure behavior on clean systems.

## Parking lot

These are directions, not scheduled work. Move an item upward only when a
concrete need and its prerequisites justify design work.

- [ ] PK3 and directory resources.
- [ ] Detect loaded mod map formats and activate the appropriate compatibility
  path (vanilla, limit-removing, Boom, Hexen or UDMF). The scene builder
  rejects Hexen-format maps today (Sonic.wad MAP27).
- [ ] DeHackEd support.
- [ ] UDMF and extended map formats.
- [ ] Data-driven actors, weapons, states and game definitions.
- [ ] Additional game families in release-order preference.
- [ ] Slopes, 3D floors, portals and polyobjects.
- [ ] Colored lights.
- [ ] Dynamic lighting and expanded material/texture formats.
- [ ] Scripting, console and configuration-variable systems.
- [ ] Modding and developer inspection tools.
- [ ] Evaluate `cargo-mutants` on selected resource decoding and gameplay tests.
- [ ] Controller and accessibility expansion.
- [ ] Multiplayer after simulation ownership and determinism are established.
- [ ] Redlink-defined demo recording/playback; historical demo compatibility
  remains out of scope.
  - [ ] Maybe, just *maybe*, still consider being able to play back demos.
  - [ ] Maybe don't introduce a custom demo format either, nobody would use it.
- [ ] ZScript compatibility is extremely ambitious and far plan, out of question.

## Questions to resolve when relevant

- [ ] When launched without an IWAD or PWAD, should Redlink show an IWAD title
  screen by default? If several IWADs are available, how should it choose one?
- [ ] What representation should own sector plane topology independently of
  renderer batches?
- [ ] Should the initial visibility system consume WAD BSP data directly or
  build an engine-owned spatial index?
- [ ] What reproducibility guarantees are required before actor simulation
  grows beyond elapsed-time player movement?
- [ ] Which freely licensed maps should form the first committed visual and
  gameplay corpus?

## Checklist for each active item

- [ ] State the observable result and current exclusions.
- [ ] Establish a baseline diagnostic, fixture or measurement.
- [ ] Confirm subsystem ownership and dependency direction.
- [ ] Add focused behavior, boundary and malformed-input tests where relevant.
- [ ] Compare performance-sensitive changes with the baseline.
- [ ] Update architecture and compatibility documentation when facts change.
- [ ] Run the narrowest relevant check while iterating.
- [ ] Run `cargo xtask check` before completing implementation work.
