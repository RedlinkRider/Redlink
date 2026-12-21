# Working TODO

This is Redlink's mutable development queue. Add, remove, reorder, split and
expand items whenever implementation evidence changes the useful next steps.
It is not a release plan, compatibility promise or permanent record.

Keep near-term items concrete. Keep distant items coarse until their
prerequisites and architecture are understood. Completed items should normally
be removed; significant completed work belongs in Git history and should be
summarized in the [changelog](../CHANGELOG.md) according to its
[policy](versioning/changelog-policy.md).

## Mandatory for next release

- [ ] Ship third-party license notices with binary builds. Generate them from
  the dependency tree with `cargo-about`, separately for each build target and
  feature set released, and include the file in every binary package.
- [ ] Rewrite the licensing documents by hand, without LLM tools; agents must
  not draft them:
  - [ ] [Third-party notices](third-party-notices.md), keeping the required
    license texts verbatim.
  - [ ] [Original game strings](licensing/original-strings.md), settling its
    open point on the "or any later version" grant.
  - [ ] [Provenance review](licensing/2026-12-09-gpl3-provenance-review.md),
    which still cites a no-code-copied sentence the README no longer has.
- [ ] `cargo update`.

## Bugs

- [ ] Changing AV Ghosts Compatibility Flag doesn't erase existing ghosts.
- [ ] Handle Lost Soul bouncing off from floor
- [ ] Semi-epileptic sector lighting blinking when moving in freeflight.
- [ ] Gravity often applied on "flying" corpses when the player touches them.
- [ ] It is possible to get stuck into walls on sharp edges when running.
- [ ] After obtaining the chainsaw, it's impossible to switch back to hand.
- [ ] Gravity is applied on explosion effects coming from the IoS.
- [ ] Sprite distance from ground still doesn't fit everywhere (berserk pack, invulnerability, etc)
- [ ] OPL music plays one octave too low. `frequency_values` in `crates/audio/src/opl.rs` gives note 69 440 Hz where
  DMX, as Chocolate Doom's `FrequencyForVoice` reproduces it, gives about 880 Hz.
- [ ] OPL notes fade less with velocity and volume than in DMX: Chocolate Doom's `SetVoiceVolume` attenuates about
  twice as much in decibels, ignores the carrier's own level, and takes the quieter of the patch and note levels for an
  additive modulator. See `adjust_level`.
- [ ] The "Entering" page puts the next level's name at row 34. The original (`WI_drawEL`) puts it at 2 plus 5/4 of the
  name's height, 17 in Doom. Both pages should also drop the fraction, as its integer division does.

## Next: movement and visual polish

- [ ] Compare walking and running speed against Helion on a real map: same
  thrust, friction and momentum cap; the walking top speed is about 292
  units per second and running about 583.
- [ ] Optionally fit skies taller than 128 rows vertically, as Helion's
  default "Dynamic" sky mode does. Its "Vanilla" mode places them as the
  original does, which Redlink does now.
- [ ] Use on a double click of the forward mouse button, as the original
  does, behind a setting.
- [ ] Make the sky cheaper to shade: use a representative scene to isolate
  angle maths, texture reads and edge-fade costs, then evaluate drawing the
  sky last with fixed camera input and an otherwise idle machine.
- [ ] Audit existing code and documentation names against
  `docs/glossary.md` and rename non-glossary terms in mechanical commits.
  Extend the glossary with further topics (weapons, status bar, menus,
  sound, WAD lumps) as they are implemented.
- [ ] Default ghost monsters from the compatibility level (off from Boom on).

## Next: engine crate shape

Findings from the engine-as-a-library review. Do these after Phase B of the
parity plan unless a step is needed sooner.

- [ ] Finish the [public API audit](rust-api-guidelines.md#public-api-audit) for
  definitions, resources, engine, render and scene.
  - [ ] Give each remaining public operation a tested example or a link to a
    shared example that exercises it.
  - [ ] Finish reviewing public contracts for naming, trait implementations,
    invariants, failure behavior and ownership costs. Record intentional
    exceptions and verify target-specific APIs where applicable.

- [ ] Check links, heading anchors and named files of the documents in
  `cargo xtask check`.
- [ ] Count the test lines separately in `cargo xtask stats` so the crate
  sizes show production code only.
- [ ] Reassess splitting `redlink-engine` into smaller crates (for example
  world data, simulation and automap) once the `World` type and the narrower
  API have settled. Check which consumers need independent builds and which
  interfaces can stay small. In particular, automap line classification
  reads live sector heights and line specials.
- [ ] More logging, through the `tracing` crate already in use.
- [ ] Architectural thinking about potential cross-polinating of components.
  - [ ] E.g. can Redlink add fuzz effect on any monster? Or any **thing**?

## Later: app modules and crate boundaries

- [ ] Review the responsibility of each non-test Rust module. `redlink`,
  `redlink-render`, `redlink-resources` and `redlink-engine` are done.
  Describe each module's job in one sentence and use
  responsibilities that change independently as candidates for splits. Add short
  `//!` docs where the module's purpose, ownership, or caller obligations are
  unclear from the code. Record boundaries that span crates or subsystems in the architecture docs.
- [ ] Move the drawing of the main menu, the Options list and the HUD to `redlink-ui`, as
  [planned](architecture/presentation-ui.md#scope-and-migration). Each reads engine or app types
  today, so give it a snapshot of plain values first.
- [ ] Drop the `let _ =` in front of `ScreenUi` setters in `crates/app/src`, most of them in
  `menu/layout.rs` and `window/loading.rs`. The setters return a plain `bool` that may be ignored.
- [ ] Once both production callers use those operations, update the offscreen example to teach
  them. Walk through opening the IWAD, loading the level, preparing the scene and artwork,
  positioning the camera at player one’s start, rendering, and writing the PPM. Explain each
  import group and preserve the standalone read-map introduction. Compare the E1M1 player-start
  image before and after on the same backend.
- [ ] Reassess extracting CPU scene construction from `redlink-render` if a
  standalone geometry tool or CI job needs to compile without `wgpu`.
  `build_map_scene` already accepts decoded map and texture data and returns a
  CPU scene. The native geometry inspection command exercises the same builder
  as normal startup without initializing a GPU. If extracted, preserve the
  shared scene-building path and the scene-to-upload index conventions.

## Dev features

- [ ] Use `redlink-scene` in a map editor or WAD browser to preview maps with
  Redlink's textures and sprite placement.
- [ ] Run batches of fixed views across a map corpus and compare their
  snapshots against reference PNGs with `dev snapshot --against`.
- [ ] Inspect or export the triangle mesh Redlink draws to help diagnose
  missing walls, floors, and ceilings.
- [ ] Have a developer view mode.
  - [ ] no-weapon, no headbob, no monster-reaction state
  - [ ] having the "crosshair" on a sector or linedef outlines it
  - [ ] selected sector/linedef has properties on screen
  - [ ] When cheat codes are about to enter, display the buffer somewhere
- [ ] Headless frame checks for screen switches. The renderer needs a window surface and `Session` 
      needs the renderer, so neither an agent nor a test can see which frames a switch presents 
      (level exit, loading, intermission, finale, menus). Add whatever that needs: an offscreen 
      renderer target, a session harness without a window, or a frame log of what each presented 
      frame held (screen, scene, wipe). First case: the exit switch must show flipped before the
      intermission melts in.
- [ ] Fine tune debug menu for multiple resolutions.
- [ ] UI builder documentation for Redlink-specific menus.
- [ ] Display NOCLIP under FPS and rename it from NOCLIP, but we may display NOCLIP when IDCLIP?

## Later: classic Doom completeness

Expand these into smaller tasks only as their prerequisites become active.

- [ ] Audio left over from the audio parity series (see `docs/audio-parity.md`):
  - [ ] DSITMBK when an item respawns, once a deathmatch mode respawns items.
  - [ ] An option for random sound pitch, off by default as in Doom 1.9 and
    Helion.
  - [ ] The original's map 8 exception to the sound hearing range.
  - [ ] Multiplayer chat cues.
  - [ ] Save and load cues on F2, F3, F6 and F9, once saving exists.
  - [ ] Integrate FluidSynth or something like that with a SoundFont if feasible.
- [ ] Implement compatibility with notable engine bugs (on/off):
  - [ ] any other later proven to be matter of interest.
  - [ ] Also do a more thorough research for neede compatibility options.
- [ ] Versioned, validated save and load support, with the Load and Save
  menus and the quicksave and quickload keys (F2, F3, F6, F9).
- [ ] Screenshots: Print Screen saves the finished frame as a numbered PNG,
  as the original's `M_ScreenShot` saves PCX files (Helion saves PNGs under
  its user-data folder). Parked by the owner as unimportant.
- [ ] Maintain a licensed compatibility corpus with layer-specific results.
- [ ] Complete documented Doom and Doom II campaign smoke checks using
  contributor-supplied IWADs.
- [ ] Run an end-to-end linedef action map that exercises floors, lifts,
  stairs, donuts, ceilings, lights, scrolling, keys, teleports, shot actions,
  crushers and exits through player controls. Compare observed behavior with
  the [action reference](linedef-action-reference.md).
- [ ] Prepare early on into the architecture/basics phase for exposing engine
  features for a potential future ZScript implementation.
- [ ] Have a soft attempt at demo playback.
  - [ ] Make the cli flag actually initiate with demo playing.
  - [ ] Add the randomizer table thing from the original source code.
  - [ ] When the engine detects a demo playback is initiated, switch randomizer 
        "mode" to that table.
  - [ ] Do whatever else is required for functional demo playback.

## Later: scripting and Boom

- [ ] Exercise DECORATE inheritance, property overrides and state-label resolution with one
  small actor definition. See [actor architecture](architecture/actors.md#preparing-for-mod-defined-behavior).
- [ ] Prepare map metadata handling for UMAPINFO.
- [ ] With Boom and MBF support: scrolling and animated sky textures, the
  fire sky and MBF's sky-transfer lines (271 and 272), as Helion supports
  them.
- [ ] Tabulate Boom and MBF numbered extended specials (85, 142 onwards) and
  MBF21 additions in the semantic special model.
- [ ] Let the player choose the compatibility level, automatic by default,
  in the menu and the configuration file, with an optional `-complevel`.
- [ ] Weak spots of the automatic choice (`ResourceStore::compat_level`):
  - [ ] A vanilla WAD with a stray Boom number runs under Boom rules, and
    the player cannot override it. The log names the map and record.
  - [ ] A Boom WAD without Boom specials or a `COMPLVL` lump runs as
    Doom 1.9, so its `ANIMATED` and `SWITCHES` lumps are ignored.
  - [ ] Each WAD is judged alone: a `COMPLVL` lump or Boom maps in one
    add-on do not affect maps in another.
  - [ ] MBF and MBF21 WADs run under Boom rules, with a warning in the log
    only, and only when `COMPLVL` names the level.
  - [ ] UMAPINFO is not considered.
- [ ] Translucency (not fuzz!!), in a way it will be applicable to everything
      in the future, any sprite, not only walls.

## Later: minor additions

- [ ] Be able to jump to the end when intermission texts are rendered.
- [ ] Activate reserved CLI options as their owning systems are implemented.
- [ ] Automap: a comparison of GPU line mapping with classic marking, per
  [Automap architecture](architecture/automap.md).
- [ ] Add a generated or freely licensed end-to-end traversal map covering
  equal-height portals, 24/25-unit steps, low openings, ledges, diagonal walls,
  corners and narrow corridors.
- [ ] Validate traversal manually and with recorded diagnostics across a broader
  contributor-supplied Doom/Doom II and freely licensed map corpus.
- [ ] Add generated-input testing for untrusted WAD, map and graphics decoders.
  Use property tests for invariants on structured inputs and coverage-guided
  fuzz targets for byte-oriented parsers and decoders, including boundary,
  malformed, truncated and oversized data. Seed fuzzers with generated or
  freely licensed inputs; promote minimized failures to deterministic
  regression tests. Assert bounded resource use and contextual errors as well
  as absence of panics, and add fuzz smoke runs to the regular check workflow.
  Done: property tests for WAD mounting, pictures, flats and map lumps. Left:
  fuzz targets and their seeds, resource-use bounds, and the smoke runs.
- [ ] Track full game time, not only current level, on automap stats.

## Later: settings

- [ ] Lock simulation and user input of opened map when another would be opened.
  - [ ] maybe not a setting and enforce loading screen on IDCLEV too?
- [ ] Fullscreen HUD requires fine-tuning.
- [ ] For invisible monster fuzz, the algorithm should use the original solution primarily. Keep the current one, presumably from Helion, as an adjustable option for fuzz rendering with a config/setting param.
- [ ] May worth trying to support this: <https://github.com/lizzieshinkicker/Cacoco>
- [ ] Adjustable background flat for settings.
- [ ] Gameplay settings: pistol start, fall damage, and double damage taken
  on Nightmare, the counterpart of the Baby halving (not in the original).
- [ ] Ingame console with logging and all
- [ ] Flag for showing ENDOOM screen
- [ ] Render player on free-flight mode
- [ ] Very quick and easy access for mod loading without flags or outside windows.
- [ ] Separate menu for mod settings; store them appropriately flagged in the CFG.
- [ ] Establish, handle and document  common system path defaults for file configs.
- [ ] Evaluate whether CFG is the best format here?
- [ ] Editable seed.
- [ ] Read per-map pixel stretch from MAPINFO's `pixelstretch`.
- [ ] Free flight mode: adjustable speed
- [ ] Setting: should we preserve IDDT across maps? Setting for it?
- [ ] Setting: display active cheats? is it important?
- [ ] Holding down arrow buttons should progress scale values.

## Later: Redlink features

- [ ] Examine the idea of a preferably localized PWAD database.
  - [ ] Naturally it involves IWAD/PWAD detection via md5 hash. is this the best approach?
- [ ] Have an on-the-fly generated in-engine WAD browser.
- [ ] When the "detected map name" is identical to that of the IWAD, or there's no other
      specification, get the actual name from somewhere and display that. Not sure if
      there's a vanilla/Boom non-UMAPINFO way to do that though.
- [ ] Notify player about secrets being revealed.
- [ ] Add music selection setting.
- [ ] More meaningful and live loading of maps.
- [ ] In menu, apply a shader on selected items that "work on every menu shape or color"

## Later: dangling fixes

- [ ] Node handling overall seems to be buggy, regressions included.
- [ ] Load maps whose BSP nodes have a zero-length partition, such as
  REKKR.wad E1M5, E3M5 and E3M6, as the original does.
- [ ] Find why culling clusters on the GPU takes longer than on the CPU, most
  clearly on the Intel GPU (see
  [Measurements](architecture/visibility.md#measurements)), and close the gap.
- [ ] Have a threshold in loading time under which loading screen isn't used.
  - [ ] Is it even feasible?
- [ ] Ad Mortem, Map18: there's a section with what supposed to be a spinning starry sky (for lack of a better description). It does this in DSDA, Nyan, and Nugget. In Helion, the starry sky texture is there, but it's not spinning/rotating.
- [ ] HDoom 64 for Doom 2, Map01: Music just doesn't play. Console states "Cannot find music track: MAP01E". The lumpname is D_MAP01E. Again, works in DSDA, Nyan, and Nugget otherwise.

## Later: distribution

- [ ] Run [Native target evaluation](../.github/workflows/native-target-evaluation.yml)
  and record the results, including the Windows GNU test compilation limit.
- [ ] Evaluate the lifecycle, touch controls and packaging needed for Android
  ARM64 (`aarch64-linux-android`).
- [ ] Add CI and reproducible release builds for the supported matrix.
- [ ] Define platform paths for saves, logs and resources, beside the
  configuration folder settings already use.
- [ ] Audit distributed dependencies, assets, licenses and notices.
- [ ] Test installation and startup failure behavior on clean systems.
- [ ] Multi-language support.
- [ ] Give proof that there are many commits but a vast majority of them are of manageable size.

## Later: performance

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
- [ ] Above ~15k monsters, performance starts degrading. Start conceiving
  a way, or ways, to prevent this too.

## Parking lot

These are directions, not scheduled work. Move an item upward only when a
concrete need and its prerequisites justify design work.

- [ ] Add Woof as technical reference.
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
  - [ ] Continue the half-finished node builder parked in
    `~/.cache/redlink-parked/nodebuilder/` (patch, base commit and notes on
    the steps left). It loads planisf2 MAP01 but is not yet checked visually
    or tested.
  - [ ] "Should be noted that recent versions of Woof already compile data 
    for maps that are entirely missing NODES/SSECTORS/SEGS/BLOCKMAP/REJECT lumps.

    Almost all ports already build BLOCKMAP if zero-size or too large, and pad 
    REJECT if zero-size or too short, but not the other three because there's 
    no demo-compatible precedent for strictly demo-compatible ports, like DSDA 
    and Woof, to rely on -- on Woof's end we have NanoBSP for the casual 
    (non-demo) use-case scenario. https://doomwiki.org/wiki/Node_builder#Internal_builders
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
- [ ] Controller and accessibility expansion.
- [ ] Multiplayer after simulation ownership and determinism are established:
  co-op, deathmatch and the chat line.
- [ ] Redlink-defined demo recording/playback; historical demo compatibility
  remains out of scope.
  - [ ] Maybe, just *maybe*, still consider being able to play back demos.
  - [ ] Maybe don't introduce a custom demo format either, nobody would use it.
  - [ ] This would require original Doom random generator though...
    `GameplayRandom::byte` in `crates/engine/src/random.rs` is the only
    source of gameplay random numbers, so a sequence can be swapped in there.
    The original's table must not be copied from its source; demos would
    also need the original's fixed-point maths.
- [ ] Support press release versions.
- [ ] Implement Doom-focused UMAPINFO support in stages. Start with map
  titles, labels and normal/secret route overrides; add intermission, finale,
  episode, sky/music and boss-action metadata as their owning systems become
  available. Pin the specification revision and retain parsed metadata.
- [ ] Evaluate ZDoom `MAPINFO` and `ZMAPINFO` for campaign and engine settings
  beyond UMAPINFO.
- [ ] ZScript compatibility is extremely ambitious and far plan, out of question.
- [ ] Re-think threading before attempting to make the experimental
  `wasm32-unknown-unknown` browser build work. The current threading model is
  incompatible with the browser target; design and verify a browser worker or
  executor approach before restoring WebAssembly as a supported target.
- [ ] Fix the browser build: `cargo check -p redlink --target
  wasm32-unknown-unknown` fails in `web/mod.rs` (`window` is unresolved) and in
  `window/mod.rs` (a startup tuple is dereferenced). Seen at `06c0ce8` and
  later; the workspace check builds only native targets, so it passes.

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
- [ ] Which freely licensed maps should form the first committed visual and
  gameplay corpus?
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
