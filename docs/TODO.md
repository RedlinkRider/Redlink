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
- [ ] Add generated-input testing for untrusted WAD, map and graphics decoders.
  Use property tests for invariants on structured inputs and coverage-guided
  fuzz targets for byte-oriented parsers and decoders, including boundary,
  malformed, truncated and oversized data. Seed fuzzers with generated or
  freely licensed inputs; promote minimized failures to deterministic
  regression tests. Assert bounded resource use and contextual errors as well
  as absence of panics, and add fuzz smoke runs to the regular check workflow.
- [ ] Investigate and fix remaining missing floor or ceiling triangles using
  the headless geometry diagnostic before changing the reconstruction again.
  In one large tested map, 43 of 44 rejected leaves already had cells under
  0.01 square units before seg clipping. One single-seg leaf had a cell of
  about 7,300 square units on the back side of its seg's linedef, so clipping
  by the seg emptied it, with or without partition repair. Check whether
  another leaf covers that area or whether it is a visible hole; if a hole,
  find which node puts the leaf on the wrong side.
- [ ] Investigate XNOD BSP rejections in mods: in one tested map, 14,426
  single-seg leaves collapse to zero-area cells before seg clipping. Compare
  source node paths with Redlink's reconstruction, then preserve renderable
  cells or document genuinely degenerate ones.
  - [ ] Compatibility question: should a map count as compatible when these
    collapsed leaves are skipped, or must every leaf produce a nonzero plane?
- [ ] Pursue occlusion culling as decided in
  [Visibility and culling](visibility-architecture.md#decision), measuring
  each step before the next.
  - [ ] Add two-phase GPU hierarchical-depth occlusion with indirect draws
    on capability-verified backends. On hold: the draft behind
    `--dev-gpu-occlusion` (hierarchical depth, `cull_first`/`cull_second`,
    split main pass) renders on Tiger Lake but took 5.2-6.0 ms of main
    pass against 2.3 ms for CPU culling on MAP29. Still to test, one at a
    time and back to back:
    - Cost of making the depth target sampled, alone (frustum mode).
    - Cost of the pyramid build alone, and of splitting the main pass.
    - Whether occlusion hides geometry it should not: compare screenshots of
      a fixed view with input ignored, since live input moved the camera.
    - IWAD-sized maps, where occlusion hides little.
    - The RTX 3050 Ti, to tell Intel-specific costs from design costs.
- [ ] Cull geometry hidden behind nearer walls; decide between the WAD's BSP
  nodes and engine-owned structures. Helps indoor maps more than vast ones.
- [ ] Re-measure the depth pre-pass once culling cuts the geometry drawn; it
  lost on Ancient Aliens MAP29 by doubling geometry work (see
  platform-rendering-architecture).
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
- [ ] Build a repeatable renderer benchmark suite. Select small, large and
  stress maps with fixed start views, backends, resolutions and build settings;
  record warm-up, repeated runs, hardware and driver details, and compare
  against a stored baseline. Capture CPU and GPU pass times plus startup,
  upload, geometry and batch counts. Separate exploratory `--frame-stats`
  observations from controlled benchmark results, and set regression budgets
  only after measuring normal run-to-run variance.
- [ ] Compatibility: 32px-wide places
- [ ] Erase instructions and results that involve specific maps
  - At least Ancient Aliens MAP29.
  - Find better benchmarking locations.

## Next: playable vertical slice

- [ ] Add a headless runtime mode that can load and run the engine without
  creating a rendering window.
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
- [ ] Add definitions for monsters and dynamic actors, then select their
  directional frames. The four remaining miscellaneous IDs are weapon pickups.
- [ ] Connect stored power-up timers to their gameplay and presentation
  effects, including berserk melee strength, invisibility, light amplification,
  automap behavior and MegaSphere game-mode filtering.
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
- [ ] Implement monster-only teleport specials 125 and 126 once dynamic actors
  can move across linedefs.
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
- [ ] Add a shared 35 Hz level clock with an observable tick counter for a
  debug display near the "Redlink" label; keep render-frame counts separate.
- [ ] Add a shared deterministic gameplay random stream for Doom's stochastic
  decisions, including partial radiation-suit leaks.
- [ ] Implement secrets and the timed sector doors (types 10 and 14).
- [ ] More meaningful and live loading of maps.
- [ ] Verify animations; I suspect frames being cut down here and there.
- [ ] Doomguy HUD animation.
- [ ] Mini HUD requires fine-tuning. It's also obscured by messages.
- [ ] how can the IoS spawner work on Doom1 loading screens?
- [ ] Teleportation doesn't spawn a teleport flare thing.

## Next: movement and visual polish

- [ ] Investigate ledges players cannot get over and calibrate movement speed
  against reference implementations.
- [ ] Add an always-run option and verify normal and running speed values
  against reference implementations.
- [ ] Stop moving platforms from vibrating while in motion.
- [ ] Prevent the sky from duplicating or mirroring at the screen edges.
- [ ] Add a vertical-center-look option that disables vertical mouse movement
  when enabled.
- [ ] Make the sky cheaper to shade: it is about half of Ancient Aliens
  MAP29's main pass when culling leaves about 5% of its geometry (see
  platform-rendering-architecture). Find whether the angle maths, the
  texture reads or the edge fade cost most, then retry drawing the sky
  last (Git stash "sky-last ordering (unproven)"); measure only on an
  otherwise idle machine, with no input reaching the test window.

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
- [ ] Complete authentic finale presentation, including episode story pages
  and Doom II's cast sequence; current finales use compact placeholder text.
- [ ] Track kills and secret discovery for classic intermission totals; item
  completion is now reported, while actor simulation and secret counters remain
  unimplemented.
- [ ] Configuration persistence and input binding.
- [ ] Implement compatibility with notable engine bugs:
  - [ ] ghost monsters;
  - [ ] invulnerability colormap bug;
  - [ ] lost soul limit;
  - [ ] any other later proven to be matter of interest.
- [ ] Make the field of view configurable: degrees horizontal at 4:3
  (default 90) and a widescreen mode, either Hor+ (today's), a fixed
  horizontal view as in the original, or a 4:3 pillarbox. Take the 1.2× pixel
  stretch per map from MAPINFO's `pixelstretch` once MAPINFO is read.
- [ ] Versioned, validated save and load support.
- [ ] Activate reserved CLI options as their owning systems are implemented.
- [ ] Maintain a licensed compatibility corpus with layer-specific results.
- [ ] Complete documented Doom and Doom II campaign smoke checks using
  contributor-supplied IWADs.
- [ ] Serious efforts at optimization, in the future, are going to be necessary.
- [ ] Prepare early on into the architecture/basics phase for exposing engine
  features for a potential future ZScript implementation.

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
- [ ] Fix the browser build: `cargo check -p redlink --target
  wasm32-unknown-unknown` fails in `web.rs` (`window` is unresolved) and in
  `window/mod.rs` (a startup tuple is dereferenced). Seen at `06c0ce8` and
  later; the workspace check builds only native targets, so it passes.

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
- [ ] Align contributor instructions on commit permissions: agents may commit
  only after explicit user approval; without it, they stage changes for the
  project owner to commit.
- [ ] Evaluate `cargo-mutants` on selected resource decoding and gameplay tests.
- [ ] Controller and accessibility expansion.
- [ ] Multiplayer after simulation ownership and determinism are established.
- [ ] Redlink-defined demo recording/playback; historical demo compatibility
  remains out of scope.
  - [ ] Maybe, just *maybe*, still consider being able to play back demos.
  - [ ] Maybe don't introduce a custom demo format either, nobody would use it.
- [ ] Implement Doom-focused UMAPINFO support in stages. Start with map
  titles, labels and normal/secret route overrides; add intermission, finale,
  episode, sky/music and boss-action metadata as their owning systems become
  available. Pin the specification revision and retain parsed metadata.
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
