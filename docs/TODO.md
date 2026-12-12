# Working TODO

This is Redlink's mutable development queue. Add, remove, reorder, split and
expand items whenever implementation evidence changes the useful next steps.
It is not a release plan, compatibility promise or permanent record.

Keep near-term items concrete. Keep distant items coarse until their
prerequisites and architecture are understood. Completed items should normally
be removed; significant completed work belongs in Git history and should be
summarized in the [changelog](../CHANGELOG.md) according to its
[policy](versioning/changelog-policy.md).

## Bugs

- [ ] Still finding invisible walls here and there, eliminate edge cases
- [ ] Verify animations; I suspect frames being cut down here and there.
- [ ] Screen palette effects light in monsters and maybe even things too
  - [ ] Also weird gamma correction effect on monsters at times
  - [ ] Maybe gun lighting effect impacts things weird ways? (gamma lvl 1)
  - [ ] The culprit: items apply filters either multiple times or with time delay.
- [ ] linedefs and sector that shouldnt block me still can (Utakata had such one)
- [ ] A lot of stuff can potentially stop animation. Invulnerability, among others. Check out other things that can do it and eliminate all. Except noclip mode, and other developer tools, nothing should impact animation, and even then it should be a flag. Note down instructions revolving these matters, and extend it to any simulation not only animations.
- [ ] Puff effect still snaps upwards to edge of raised sectors on lower walls easily.

## Now: dependable map rendering

- [ ] **Developer tools crate and view snapshot** (owner-approved plan): `redlink dev snapshot OUT.png` renders one
  view of a map to a PNG without a window, offscreen (a software adapter is allowed), so rendering bugs can be
  reproduced and compared headlessly. Done: the view from a point, with tics and lines to cross or use first. Left: map
  things and sprites in the view.
  - It joins the other developer tools in `redlink-devtools` (`redlink dev iwad`, `gpu`, `map-geometry`, `actor-sim`,
    `frame-stats`).
  - Options: map, position and angle (or the IDMYPOS message pasted), pitch, size, field of view, tics to run first,
    lines to cross or use first.
  - Use it for MAP28 and MAP31, and as the basis for per-view render regression images.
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
  Done: property tests for WAD mounting, pictures, flats and map lumps. Left:
  fuzz targets and their seeds, resource-use bounds, and the smoke runs.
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
  [Visibility and culling](architecture/visibility.md#decision), measuring
  each step before the next.
  - [ ] Add two-phase GPU hierarchical-depth occlusion with indirect draws
    on capability-verified backends. On hold: the draft behind
    `--dev-gpu-occlusion` (hierarchical depth, `cull_first`/`cull_second`,
    split main pass). Evaluate one cost at a time against the CPU path on
    suitable representative scenes:
    - Cost of making the depth target sampled, alone (frustum mode).
    - Cost of the pyramid build alone, and of splitting the main pass.
    - Whether occlusion hides geometry it should not: compare screenshots of
      a fixed view with input ignored, since live input moved the camera.
    - IWAD-sized maps, where occlusion hides little.
    - The RTX 3050 Ti, to tell Intel-specific costs from design costs.
- [ ] Cull geometry hidden behind nearer walls; decide between the WAD's BSP
  nodes and engine-owned structures. Helps indoor maps more than vast ones.
- [ ] Re-evaluate the depth pre-pass after culling reduces the geometry
  drawn, using the representative renderer workload suite.
- [ ] Find where the GL backend's remaining 1.4–1.8 times longer frames go
  (Freedoom 2 MAP01, Intel UHD Tiger Lake GT1, vsync forced off with
  `vblank_mode=0`), with a GPU profiler since GL has no pass timings. The
  earlier 2.7 times was GL waiting for the display refresh.
- [ ] Build a repeatable renderer performance suite around a balanced set of
  ordinary IWAD scenes and generated stress scenes. Replay fixed camera paths
  with input disabled; cover sparse and dense geometry, masked materials,
  broad outdoor views and occluded indoor views. Pin resolution, backend,
  build settings and adapter, report warm-up separately, and collect repeated
  CPU and GPU timings plus scene-build, upload, geometry and draw counts.
  Establish variance before setting budgets, and keep correctness captures
  beside timing results so a faster but incomplete frame cannot pass.
- [ ] Establish renderer performance budgets from the repeatable suite and
  optimize scene construction, culling, batching and uploads against those
  representative workloads.
- [ ] Any extra optimization coming to one's mind; with enemies it's horrible.
- [ ] Prevent window resizing and support preset resolutions.
  - [ ] OG: 320x200
  - [ ] 4:3/16:10 native: 640x400, 960x600, 1280x800
  - [ ] 16:9 widescreen parallels: 854x400, 1280x600
  - [ ] 4:3 aspect-corrected: 640×480, 800×600, 1024×768, 1280×960, 1600×1200
  - [ ] 16:9 high-dpi: 2560x1440, 3840x2160
  - [ ] 16:10 modern: 1440x900, 1920x1200
  - [ ] 21:9  ultrawide: 2560x1080, 3440x1440
  - [ ] 5:4 classic: 1280x1024
  - [ ] others: 1280x720, 1600x900, 1920x1080

## Next: playable vertical slice

- [ ] Extend headless running beyond `redlink dev actor-sim`: run the whole
  engine (player, sector movers and actors) without a rendering window.
- [ ] Add a generated or freely licensed end-to-end traversal map covering
  equal-height portals, 24/25-unit steps, low openings, ledges, diagonal walls,
  corners and narrow corridors.
- [ ] Validate traversal manually and with recorded diagnostics across a broader
  contributor-supplied Doom/Doom II and freely licensed map corpus.
- [ ] Verify apparent world-sprite ground sinking against Doom's spawn origin,
  lump top offsets and floor clipping; fix the general placement or clipping
  path without per-item Z nudges or changing source sprite coordinates.
- [ ] Connect stored power-up timers to their gameplay and presentation
  effects, including invisibility, light amplification, automap behavior
  and MegaSphere game-mode filtering.
- [ ] Add a pickup notification system for item names and acquired amounts;
  the brief screen flash is only pickup feedback, not a notification.
- [ ] Add sounds once an audio system exists:
  - [ ] positional sound effects for weapons, pickups, doors and lifts;
  - [ ] monster sight, active, attack, pain and death sounds, which the
    `Pain`, `Scream`, `XScream`, `Metal` and `Hoof` action functions now
    skip; and
  - [ ] the player's pain and death sounds.
- [ ] Test gun-activated actions 24, 46 and 47 in a playable map, including
  switch feedback.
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
- [ ] Show the shared 35 Hz world tic count in a debug display near the
  "Redlink" label; keep render-frame counts separate.
- [ ] More meaningful and live loading of maps.
- [ ] More comment in codes.
- [ ] Architectural thinking about potential cross-polinating of components.
  - [ ] E.g. can Redlink add fuzz effect on any monster? Or any **thing**?
- [ ] Have a threshold in loading time under which loading screen isn't used.
  - [ ] Is it even feasible?

## Next: movement and visual polish

- [ ] Investigate ledges players cannot get over and calibrate movement speed
  against reference implementations.
- [ ] Add an always-run option and verify normal and running speed values
  against reference implementations.
  - [ ] Compare against Helion on a real map: same thrust, friction and
    momentum cap; the walking top speed is about 292 units per second and
    running about 583.
- [ ] Stop moving platforms from vibrating while in motion.
- [ ] Optionally fit skies taller than 128 rows vertically, as Helion's
  default "Dynamic" sky mode does. Its "Vanilla" mode places them as the
  original does, which Redlink does now.
- [ ] With Boom and MBF support: scrolling and animated sky textures, the
  fire sky and MBF's sky-transfer lines (271 and 272), as Helion supports
  them.
- [ ] Add a vertical-center-look option that disables vertical mouse movement
  when enabled.
- [ ] Strafe with the mouse while the strafe key is held, as
  `G_BuildTiccmd` does (see `docs/vanilla-feel-audit.md`).
- [ ] Use on a double click of the forward mouse button, as the original
  does, behind a setting.
- [ ] Make the sky cheaper to shade: use a representative scene to isolate
  angle maths, texture reads and edge-fade costs, then evaluate drawing the
  sky last with fixed camera input and an otherwise idle machine.
- [ ] Audit existing code and documentation names against
  `docs/glossary.md` and rename non-glossary terms in mechanical commits.
  Extend the glossary with further topics (weapons, status bar, menus,
  sound, WAD lumps) as they are implemented.
- [ ] Move the light flicker and platform direction generators and the
  partial radiation-suit leak onto the level's `GameplayRandom` stream.
- [ ] Crush corpses in every sector their radius touches, not only the one
  under their centre, and check after each plane move rather than once per
  world tic, as classic `P_ChangeSector` does.
- [ ] Default ghost monsters from the compatibility level (off from Boom on)
  and keep the debug menu's choice with configuration persistence.
- [ ] Hit only the player, not a monster's target, with a monster missile
  that explodes as it spawns.
- [ ] Batch identical messages. Time "countdown" is then reset.

## Next: engine crate shape

Findings from the engine-as-a-library review. Do these after Phase B of the
parity plan unless a step is needed sooner.

- [ ] Add one `World` (or `Simulation`) type in `redlink-engine` that owns the
  level, sector movers, player and the single tic clock. Its entry point is
  `tick(commands)`, so a caller no longer keeps three objects in step.
  - [ ] Run the player tic from that clock instead of the body's own
    `tic_remainder`, so the player and the movers cannot differ by a tic.
  - [ ] Move the per-frame orchestration of `step_player` and the app's
    restart, exit and message handling behind it.
  - [ ] Build the determinism check (F1) and the allocation check (F2) on it.
- [ ] Narrow the engine's public API. `lib.rs` re-exports about 100 items.
  Make internals such as `PositionBlockReason`, `LineCrossing` and the
  per-special action enums crate-private, and give the app one small query
  surface instead.
- [ ] Rename and split the `level` module, which holds about half of the crate:
  separate the level data from the actors, their AI and missiles, and the
  player's attacks (for example `level`, `actors`, `combat`).
  - [ ] Settle simulation ownership and narrow the engine API first. Actor
    actions and missile movement share the actor arena and runtime collision
    queries. Keep related behavior in the same crate while moving modules to
    reflect the resulting owners.
- [ ] Remove the engine's dependency on `redlink-resources`: build the level
  from a plain map description defined in the engine or `redlink-definitions`,
  and keep the `DecodedMap` conversion in an adapter (app or resources).
  - [ ] Inventory the reads from `RuntimeLevel::source_map` and the retained
    `DecodedMap` before defining the input. Preserve the format checks for
    spawn and reset, the sky-ceiling information for missiles, and the shared
    map indices used by the app and renderer. Keep parsing and original lump
    bytes in resources.
- [ ] Move game rules that live in the app into the engine: the pickup bonus
  count (C3), the intermission and finale flow, and the level restart.
- [ ] Count the test lines separately in `cargo xtask stats` so the crate
  sizes show production code only.
- [ ] Reassess splitting `redlink-engine` into smaller crates (for example
  world data, simulation and automap) once the `World` type and the narrower
  API have settled. Check which consumers need independent builds and which
  interfaces can stay small. In particular, automap line classification
  reads live sector heights and line specials.
- [ ] More logging, if Rust makes it possible.

## Later: app modules and crate boundaries

- [ ] Review the responsibility of each non-test Rust module. Start with the
  longest files: `crates/engine/src/player.rs`, `crates/app/src/menu.rs`,
  `crates/engine/src/specials/mod.rs`, and `crates/app/src/session.rs`. Describe
  each module's job in one sentence and use responsibilities that change
  independently as candidates for splits. Add short `//!` docs where the
  module's purpose, ownership, or caller obligations are unclear from the code.
  Record boundaries that span crates or subsystems in the architecture docs.
- [ ] Make `PlayerSpawnError` usable with `?` in ordinary Rust clients. Give each variant a
  readable message, implement `std::error::Error`, and remove debug-string conversion from
  the offscreen example. Review other public spawn errors for the same issue.
- [ ] Let callers pass a `CameraPose` and level time together to the renderer. Exercise both
  a player camera and a pitched snapshot; preserve callers that already supply renderer vectors.
- [ ] Share loaded-map scene preparation between app startup and developer tools. Follow the
  [proposed ownership](architecture/crates.md#shared-scene-preparation-proposal).
  Expose CPU mesh construction separately from decoding the artwork required for upload.
  Migrate both callers, preserving startup progress and timing boundaries. Verify the geometry
  report still runs without a graphics adapter and compare its output before and after.
  Compare decoded snapshot pixels on the same backend for a pitched view and an advanced mover.
- [ ] Once both production callers use those operations, update the offscreen example to teach
  them. Walk through opening the IWAD, loading the level, preparing the scene and artwork,
  positioning the camera at player one’s start, rendering, and writing the PPM. Explain each
  import group and preserve the standalone read-map introduction. Compare the E1M1 player-start
  image before and after on the same backend.

- [ ] Rename the app's internal `noclip` names (`LaunchFlags::noclip`, `toggle_noclip`, `noclip_active`,
  `noclip_text`) to free flight, in a mechanical commit. The launch switch is already `--dev-free-flight`. The
  on-screen `NOCLIP` label is the owner's call.
- [ ] Move startup sprite decoding into `crates/app/src/things/decode.rs`.
  Group sprite lump lookup, frames, rotations, mirroring, and image caching
  there. Keep the `WorldThingSprites` API and its upload and per-frame work
  together, including interpolation, lighting, and visibility checks.
- [ ] Reassess extracting CPU scene construction from `redlink-render` if a
  standalone geometry tool or CI job needs to compile without `wgpu`.
  `build_map_scene` already accepts decoded map and texture data and returns a
  CPU scene. The native geometry inspection command exercises the same builder
  as normal startup without initializing a GPU. If extracted, preserve the
  shared scene-building path and the scene-to-upload index conventions.

## Dev features

- [ ] Have a developer view mode.
  - [ ] no-weapon, no headbob, no monster-reaction state
  - [ ] having the "crosshair" on a sector or linedef outlines it
  - [ ] selected sector/linedef has properties on screen
  - [ ] When cheat codes are about to enter, display the buffer somewhere
- [ ] Headless frame checks for screen switches. The renderer needs a window surface and `Session` needs the renderer,
  so neither an agent nor a test can see which frames a switch presents (level exit, loading, intermission, finale,
  menus). Add whatever that needs: an offscreen renderer target, a session harness without a window, or a frame log of
  what each presented frame held (screen, scene, wipe). First case: the exit switch must show flipped before the
  intermission melts in.
- [ ] Fine tune debug menu for multiple resolutions.
- [ ] UI builder documentation for Redlink-specific menus.

## Later: classic Doom completeness

Expand these into smaller tasks only as their prerequisites become active.

- [ ] Sound propagation, positional audio, music and volume controls,
  including the Options menu's Sound Volume page and F4, which stay inert
  until then, and the music change `IDMUS` only reports today.
- [ ] Automap: a comparison of GPU line mapping with classic marking, per
  [Automap architecture](architecture/automap.md).
- [ ] Configuration persistence and control rebinding: save every setting
  (mouse sensitivity, always-run, the screen melt, the free-look toggle,
  gamma, messages, screen size and compatibility flags) and let controls be
  rebound. The session-only settings and one default binding table come
  first.
- [ ] Read per-map pixel stretch from MAPINFO's `pixelstretch`.
- [ ] Implement compatibility with notable engine bugs (on/off):
  - [ ] invulnerability colormap bug;
  - [ ] lost soul limit;
  - [ ] blocklink misses: movement checks search only `MAXRADIUS` (32)
    beyond the mover, so actors wider than that, such as the Mancubus,
    Arachnotron and Spider Mastermind, are sometimes not found and can be
    walked into. Redlink finds them all today;
  - [ ] any other later proven to be matter of interest.
  - [ ] Also do a more thorough research for neede compatibility options.
- [ ] Versioned, validated save and load support, with the Load and Save
  menus and the quicksave and quickload keys (F2, F3, F6, F9).
- [ ] Screenshots: Print Screen saves the finished frame as a numbered PNG,
  as the original's `M_ScreenShot` saves PCX files (Helion saves PNGs under
  its user-data folder). Parked by the owner as unimportant.
- [ ] Activate reserved CLI options as their owning systems are implemented.
- [ ] Maintain a licensed compatibility corpus with layer-specific results.
- [ ] Complete documented Doom and Doom II campaign smoke checks using
  contributor-supplied IWADs.
- [ ] Serious efforts at optimization, in the future, are going to be necessary.
- [ ] Prepare early on into the architecture/basics phase for exposing engine
  features for a potential future ZScript implementation.
  - [ ] Test actor lookup after removal and slot reuse, including removal during an action.
  - [ ] Exercise DECORATE inheritance, property overrides and state-label resolution with one
    small actor definition. See [actor architecture](architecture/actors.md#preparing-for-mod-defined-behavior).
  - [ ] Prepare map metadata handling for UMAPINFO.
- [ ] Editable seed.
- [ ] Turn off automap on dying.

## Later: settings

- [ ] Clear screen buffer before drawing for HoM effect. (Helion)
- [ ] Lock simulation and user input of opened map when another would be opened.
  - [ ] maybe not a setting and enforce loading screen on IDCLEV too?
- [ ] Mini HUD requires fine-tuning.
- [ ] For invisible monster fuzz, the algorithm should use the original solution primarily. Keep the current one, presumably from Helion, as an adjustable option for fuzz rendering with a config/setting param.
- [ ] May worth trying to support this: <https://github.com/lizzieshinkicker/Cacoco>
- [ ] Adjustable background flat for settings.
- [ ] Gameplay settings: pistol start, fall damage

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
- [ ] Multi-language support.
- [ ] Give proof that there are many commits but a vast majority of them are of manageable size.

## Later: platform support

- [ ] Re-think threading before attempting to make the experimental
  `wasm32-unknown-unknown` browser build work. The current threading model is
  incompatible with the browser target; design and verify a browser worker or
  executor approach before restoring WebAssembly as a supported target.
- [ ] Fix the browser build: `cargo check -p redlink --target
  wasm32-unknown-unknown` fails in `web.rs` (`window` is unresolved) and in
  `window/mod.rs` (a startup tuple is dereferenced). Seen at `06c0ce8` and
  later; the workspace check builds only native targets, so it passes.

## Parking lot

These are directions, not scheduled work. Move an item upward only when a
concrete need and its prerequisites justify design work.

- [ ] PK3 and directory resources.
- [ ] Build nodes at load time for maps that lack them, such as
  planisf2.wad, whose map has only its five data lumps. crustywad's
  `nodebuild` feature already provides `build_nodes`, `build_blockmap` and
  `build_reject`.
  - [ ] First, build only the lumps a map lacks or that fail to load. Nodes,
    REJECT and BLOCKMAP built this way will not reproduce the quirks of the
    map's original tools. Measure load time on the largest maps before
    deciding whether to cache the results.
  - [ ] Later, evaluate crustywad's GL nodes for rendering: their leaves are
    closed polygons, which may remove some of the floor and ceiling
    reconstruction work behind the missing-triangle items above.
- [ ] Detect loaded mod map formats and activate the appropriate compatibility
  path (vanilla, limit-removing, Boom, Hexen or UDMF). The scene builder
  rejects Hexen-format maps today (Sonic.wad MAP27).
  - [ ] Verify Boom voodoo doll conveyors, walkover triggers and sector mover
    timing against the original *Going Down* and *Ancient Aliens* releases.
  - [ ] Evaluate `OPTIONS` alongside `COMPLVL`, and `MUSINFO` for in-map
    music changes.
- [ ] DeHackEd support, including Freedoom's own strings from its IWAD's
  embedded DEHACKED lump.
  - [ ] Use a small classic patch to verify that two actors referencing the same numbered frame
    both observe an edit to it; record the expected state sequence before choosing storage.
  - [ ] Cover BEX and MBF code pointers, MBF21 parameterized actions,
    DEHEXTRA's additional slots and DSDHacked's extensible tables. Use
    *Eviternity II* as an MBF21 compatibility target and DECOHack-generated
    patches as fixtures.
  - [ ] Track the [MBF2y draft](https://github.com/doom-cross-port-collab/mbf2y)
    and revisit it when mods require it.
- [ ] Evaluate [ID24](https://github.com/doom-cross-port-collab/id24) against
  *Legacy of Rust*. Track `ID24HACKED`, `GAMECONF`, mapping additions,
  `SBARDEF`, `SKYDEFS`, and intermission and finale definitions.
- [ ] UDMF and extended map formats. Verify Hexen binary maps and individual
  UDMF namespaces, including their action semantics.
- [ ] Evaluate ZDoom resource definitions alongside PK3 support. Cover
  `SNDINFO` and `SNDSEQ` for sound, `TEXTURES` and `ANIMDEFS` for images,
  `LANGUAGE` for strings, `GLDEFS` for lighting, and `SBARINFO` and `MENUDEF`
  for HUDs and menus. Verify individual features before using *MyHouse.pk3*
  as an end-to-end target.
- [ ] Data-driven actors, weapons, states and game definitions.
- [ ] Additional game families in release-order preference.
- [ ] Slopes, 3D floors, portals and polyobjects.
- [ ] Colored lights.
- [ ] Dynamic lighting and expanded material/texture formats.
- [ ] Scripting, console and configuration-variable systems.
  - [ ] Revisit the mover interface when scripted actors need distinct
    physical behavior. A shared interface could cover clearance, floor carry,
    and crushing. Keep weapon and player feedback updates in the simulation's
    tic sequence. Scripts that drive existing actors can use actor handles,
    scoped queries, and commands at defined points in the tic.
  - [ ] Revisit `ScreenUiBuilder` when authored or scripted HUD layouts need
    a construction phase. A build step could resolve named assets, validate
    element references, or prepare a layout that the live UI updates through
    stable handles. Picture and animation insertion already have a
    construction-only API.
- [ ] Revisit startup phases when a launcher or headless host needs to prepare
  a level independently of windowed presentation. Represent waiting for an
  IWAD, preparing a level, and preparing presentation assets where those
  phases are observable. A completed mounted scene can require its resource
  store at construction.
- [ ] Preserve the conversion from semantic scene geometry to checked GPU
  table indices. Reassess how mesh and upload types are shared if an
  independent scene crate or a backend with different input requirements
  gives the representations separate contracts.
- [ ] Modding and developer inspection tools.
- [ ] Evaluate port-specific formats when targeting a mod that uses them.
  - [ ] Eternity EDF, ExtraData and UDMF extensions for *Heartland*.
  - [ ] EDGE-Classic DDF, RTS, Lua and legacy COAL. Use *Operation: Arctic
    Wolf Revisited* as a reference.
  - [ ] Doom Legacy FraggleScript for mods such as *Nimrod*.
- [ ] Align contributor instructions on commit permissions: agents may commit
  only after explicit user approval; without it, they stage changes for the
  project owner to commit.
- [ ] Evaluate `cargo-mutants` on selected resource decoding and gameplay tests.
- [ ] Controller and accessibility expansion.
- [ ] Multiplayer after simulation ownership and determinism are established:
  co-op, deathmatch and the chat line.
- [ ] Redlink-defined demo recording/playback; historical demo compatibility
  remains out of scope.
  - [ ] Maybe, just *maybe*, still consider being able to play back demos.
  - [ ] Maybe don't introduce a custom demo format either, nobody would use it.
  - [ ] This would require original Doom random generator though...
- [ ] Support press release versions.
- [ ] Implement Doom-focused UMAPINFO support in stages. Start with map
  titles, labels and normal/secret route overrides; add intermission, finale,
  episode, sky/music and boss-action metadata as their owning systems become
  available. Pin the specification revision and retain parsed metadata.
- [ ] Evaluate ZDoom `MAPINFO` and `ZMAPINFO` for campaign and engine settings
  beyond UMAPINFO.
- [ ] ZScript compatibility is extremely ambitious and far plan, out of question.

## Unhinged ideas for the very far future

- [ ] Integration of outer software via modding and engine APIs.
  - [ ] Reading data of other games like Qud-in-Doom
  - [ ] Spotify?
- [ ] Be the base for actual game development
- [ ] If possible and makes any sense, have first-order support for Jimmy's Jukebox.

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
- [ ] Is this project supposed to be a workspace or a package?
  - [ ] Workspace is only used because of xtask. Is it Rust best practice?
- [ ] How should Redlink treat games that share a base: Doom and Freedoom
  Phase 1, and Doom II, Freedoom Phase 2, TNT and Plutonia? Today each
  IWAD has its own profile, while gameplay, map progression and most text
  come from the shared base, and only map titles differ. Which parts belong
  to the base game, which to the edition, and what should a file named as
  one edition but holding another become?

## Checklist for each active item

- [ ] State the observable result and current exclusions.
- [ ] Establish a baseline diagnostic, fixture or measurement.
- [ ] Confirm subsystem ownership and dependency direction.
- [ ] Add focused behavior, boundary and malformed-input tests where relevant.
- [ ] Compare performance-sensitive changes with the baseline.
- [ ] Update architecture and compatibility documentation when facts change.
- [ ] Run the narrowest relevant check while iterating.
- [ ] Run `cargo xtask check` before completing implementation work.
- [ ] Take double damage on Nightmare, the counterpart of the Baby halving (not in the original; as a setting).
