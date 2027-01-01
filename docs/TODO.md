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

Track milestone evidence separately in the [v1.0.0 readiness report](versioning/readiness.md).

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
- [ ] Every release: evaluate if a save format version step-up is needed too.

## Bugs

- [ ] Return success for `redlink --version` and `redlink --help`. Both print the expected text but exit
  with status 1 on Linux. The [tag workflow](../.github/workflows/tag-builds.yml) checks the version text only.
- [ ] Changing AV Ghosts Compatibility Flag doesn't erase existing ghosts.
- [ ] Handle Lost Soul bouncing off from floor
- [ ] Semi-epileptic sector lighting blinking when moving in freeflight.
- [ ] It is possible to get stuck into walls on sharp edges when running.
- [ ] Gravity is applied on explosion effects coming from the IoS.
- [ ] Sprite distance from ground still doesn't fit everywhere (berserk pack, invulnerability, etc)
- [ ] Sometimes I still suspect missing puff effects. Example: shooting outside the window in Doom2 MAP01. Is it maybe expected there? Also: on raised floor mini-sectors pretending doors on Comatose.
- [ ] Why autosave calls the save file "right now"?
- [ ] Boom: monsters cant move on its own on ice
- [ ] Boom: non-palette lumps are decoded on lump (not sure what gives though)
- [ ] Boom: sudden flat height changes or teleports can expose out-of-bounds. SOS_Boom MAP32's start did it. 
- [ ] Shooting through fences may not work
- [ ] Autoaim doesn't seem to work on DEH-patched enemies (example: Ancient Aliens MAP31)
- [ ] Investigate why toggling `IDCLIP` can launch a player stuck in a wall or thing.
- [ ] REKKR: reproduce the reported problem on the "Entering" screen.
- [ ] REKKR: the axe or hand remains partly visible when the player dies.

## Dev features

- [ ] Embed a playable preview in a map editor so a mapper can test a change
  without leaving the editor.
- [ ] Generate live map previews in a WAD launcher or browser with
  `redlink-scene`, using the player's selected files and load order.
- [ ] Automate headless compatibility checks across thousands of community maps.
  Record the inputs and expected behavior so a failure can be rerun on one map.
- [ ] Help mappers diagnose a linedef that didn't trigger. Show the activation
  attempted, the rule that blocked it and which sectors its tag selected.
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
  - [ ] Also in that manu, hide the Doomguy face to indicate it's not playing mode.
- [ ] Re-evalauate whether probing actually supports maps are working.
- [ ] README.md: separate "build" and "run" requirements.
- [ ] In freeflight mode, display number of particles/things/whatever on screen
  - [ ] Maybe make it a debug overlay on normal play too? Reconsider this whole thing
- [ ] Add a developer switch to freeze the world while the player moves.

## Later: classic Doom completeness

Expand these into smaller tasks only as their prerequisites become active.

- [ ] Audio left over from the audio parity series (see `docs/audio-parity.md`):
  - [ ] DSITMBK when an item respawns, once a deathmatch mode respawns items.
  - [ ] An option for random sound pitch, off by default as in Doom 1.9 and
    Helion.
  - [ ] Multiplayer chat cues.
  - [ ] Save and load cues on F2 and F3, with their menus.
  - [ ] Integrate FluidSynth or something like that with a SoundFont if feasible.
- [ ] Implement compatibility with notable engine bugs (on/off):
  - [ ] any other later proven to be matter of interest.
  - [ ] Also do a more thorough research for neede compatibility options.
- [ ] The Load Game and Save Game menus (F2, F3), with a design of their own.
  Quicksave and quickload are done; see [Saved games](architecture/saved-games.md).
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

## Later: scripting and Boom

- [ ] Evaluate [shared engine operations and scripting crates](plans/mod-integration.md) when a second caller needs spawning.

The [long-term target](compatibility/status.md#long-term-target) gives the intended order.
The [Boom to ID24 plan](plans/boom-to-id24.md) holds the steps for UMAPINFO and ID24; do not repeat them here.

- [ ] Work toward playing the original [GZDoom mods](compatibility/wad-checklist.md#gzdoom--udmf)
  unmodified. Pin the mod and reference port versions, isolate missing behaviors
  in small tests, then compare play and performance in the full mod.
  - [ ] *Brutal Doom* — test weapon switching during reloads, enemy reactions
    and effects in a crowded fight.
  - [ ] *Total Chaos* — test the Doom II mod's 3D models, inventory, progression
    between maps and resuming a saved game.
- [ ] Compare Boom's actions in play with another port: Team TNT's `BOOMEDIT.WAD`, which shows most of them, and the voodoo
  doll conveyors and timers of *Going Down* and *Ancient Aliens*. So far only tests and pictures cover them.
- [ ] Exercise DECORATE inheritance, property overrides and state-label resolution with one
  small actor definition. See [actor architecture](architecture/actors.md#preparing-for-mod-defined-behavior).
- [ ] Evaluate `MUSINFO` for in-map music changes.
- [ ] Load maps whose nodes are compressed (`ZNOD`), such as Eviternity II's MAP36 and Afternoon's MAP09.
- [ ] Look for main games, and for the files a `GAMECONF` lump names, in folders of the player's choice, such as the
  original's `DOOMWADDIR`. Today only the folders of the named WADs count.
- [ ] Let the player choose the compatibility level, automatic by default,
  in the menu and the configuration file, with an optional `-complevel`.
- [ ] Weak spots of the automatic choice (`ResourceStore::compat_level`):
  - [ ] A vanilla WAD with a stray Boom number runs under Boom rules, and
    the player cannot override it. The log names the map and record.
  - [ ] A Boom WAD without Boom specials or a `COMPLVL` lump runs as
    Doom 1.9, so its `ANIMATED` and `SWITCHES` lumps are ignored.
  - [ ] Each WAD is judged alone: a `COMPLVL` lump or Boom maps in one
    add-on do not affect maps in another.
  - [ ] Only `COMPLVL` and `GAMECONF` select the rules of MBF.
  - [ ] UMAPINFO is not considered.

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
- [ ] Show the map identifier even when the map definition omits it, as in Eviternity II.
- [ ] Check custom chapters in Eviternity, Eviternity II and Ancient Aliens.
- [ ] Play Ogg Vorbis music (example: `D_OPENIN` in Eviternity II, MAP30). `load_player` in
  `crates/app/src/audio.rs` knows only MUS and MIDI. The owner agreed to `symphonia` as the decoder, with only its Ogg
  and Vorbis parts; confirm its license before adding it.
  - [ ] Stop the previous track when the new one cannot be loaded. It plays on now.

## Later: settings

- [ ] Lock simulation and user input of opened map when another would be opened.
  - [ ] maybe not a setting and enforce loading screen on IDCLEV too?
- [ ] Fullscreen HUD requires fine-tuning.
- [ ] Minor: find out whether players prefer quicksaves that ask first or act at once (`redlink_confirm_quicksave`).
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
- [ ] Maybe message grouping is a setting too?
- [ ] Translucency: OG fuzz vs other fuzz(?) vs simple opaque vs negative blend(?) vs other?
- [ ] Setting: how much translucent things and lines cover, Boom's `tran_filter_pct`. The default stays 66%. A `TRANMAP` of the WAD, or a table that a frame or line names, goes before the setting.

## Later: Redlink features

- [ ] Examine the idea of a preferably localized PWAD database.
  - [ ] Naturally it involves IWAD/PWAD detection via md5 hash. is this the best approach?
  - [ ] Show the player which WADs are mounted, from the MD5s `ResourceStore::mounted_wads` already gives.
- [ ] Have an on-the-fly generated in-engine WAD browser.
- [ ] When the "detected map name" is identical to that of the IWAD, or there's no other
      specification, get the actual name from somewhere and display that. Not sure if
      there's a vanilla/Boom non-UMAPINFO way to do that though.
- [ ] Notify player about secrets being revealed.
- [ ] Add music selection setting.
- [ ] More meaningful and live loading of maps.
- [ ] In menu, apply a shader on selected items that "work on every menu shape or color"
- [ ] Support for commercial Doom games, potentially to the level of Definitions.
- [ ] Make on-screen messages from some of the logs, with "press any key to continue/exit..."
- [ ] A crate or even an MCP for agents to generate small test maps.
- [ ] IWAD detection: have it better separated. I want to plan it more thoroughly.
- [ ] A console! It's non-negotiable by now.
- [ ] Fully reconsider saving, it's not ergonomic.
  - [ ] Quickloading after death skips the confirmation prompt.
- [ ] True color mode as setting is inevitable.
- [ ] Better highlight, calculated from lump color if necessary.

## Later: crates

- [ ] Try the engine as a simulation library for research. Run the same map
  and inputs headlessly, vary one rule and compare outcomes tic by tic.
- [ ] Should BSP handling be a fully separated crate?
- [ ] Check the conversion from [`ScenePlane`](../crates/render/src/scene/mesh/mod.rs)
  to a plane-height index. Reject an unrepresentable sector index before arithmetic
  can overflow or wrap.
- [ ] Document that [`WaterColormaps`](../crates/scene/src/water_colormaps.rs) must
  be queried with the level it was decoded for and that its palette indices
  belong to the instance that returned them.
- [ ] If a library caller needs to recover from a failed
  [`World::restore`](../crates/engine/src/world/saved.rs), provide a way to restore
  into a fresh candidate and return it only on success. The app already uses a
  fresh world and discards it on error.

## Later: dangling fixes

- [ ] Ad Mortem, Map18: there's a section with what supposed to be a spinning starry sky (for lack of a better description). It does this in DSDA, Nyan, and Nugget. In Helion, the starry sky texture is there, but it's not spinning/rotating.
- [ ] HDoom 64 for Doom 2, Map01: Music just doesn't play. Console states "Cannot find music track: MAP01E". The lumpname is D_MAP01E. Again, works in DSDA, Nyan, and Nugget otherwise.
- [ ] Investigate mismatched IWADs, such as loading REKKR with Doom II.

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
- [ ] Document down in README the reasons for making a Rust based port.

## Later: performance

- [ ] Measure frame-time consistency on modest hardware and very large maps.
  Publish repeatable runs with median, 99th and 99.9th percentile frame times
  and the cost of a world tic during heavy fights.
- [ ] Reuse the sprites of map things that never move, mainly for weak processors. `WorldThingSprites::sync` prepares every such thing near the view again in each frame, even when nothing about it changed.
  - Measured on 2026-12-30, without a window, on the CPU of the owner's computer: sprite preparation on Comatose MAP01 took a median of 0.76 ms per view, and 0.60 ms of it remained with the actors' work left out except for their view test. A typical view there had about 7,200 sprites; the map has 674 actors. A processor four times slower would need roughly 2.4 ms for that part, of the 16.7 ms a frame has at 60 frames per second. That is an estimate.
  - [ ] First measure on weak hardware: a slow processor and an integrated graphics chip, on Comatose MAP01 and on ordinary IWAD maps. Report processor and graphics time apart, since a faster processor step does not help where the graphics chip holds the frame back. Comatose MAP01 took 9–13 ms per frame on an Intel UHD chip [even without things](architecture/visibility.md#measurements).
  - [ ] Keep each still thing's finished sprite, and renew only what changed: its light, its floor or ceiling height, its animation frame, its colormap, the picture for its side that faces the camera, and whether it was collected.
  - [ ] Keep the work on the processor or remove it. Do not move it to the graphics chip without measuring an integrated one.
  - [ ] Check that the list of sprites stays identical to today's in the same views, and compare the median and the slowest frames.
  - Smaller gains, only if weak hardware shows a need: remembering each actor's sector instead of finding it through the BSP in every frame saved 0.02–0.09 ms per view on four large maps, and leaving out the choice of rotation another 0.01–0.06 ms.
- [ ] Track peak and steady memory use as map size and actor count grow.
  Reduce allocations during play, measuring frame preparation alongside the
  existing [world tic allocation test](../crates/engine/tests/allocations.rs).
- [ ] Profile where work can overlap. Compare each change with the same inputs
  and preserve world tic order and results.
  - [ ] Prepare independent parts of a map in parallel to reduce load time.
  - [ ] Decode resources asynchronously while preserving override order.
  - [ ] Compare multithreaded visibility calculations with GPU culling.
  - [ ] Prepare scenes concurrently from a consistent view of the world.
  - [ ] Measure independent audio processing under load for missed deadlines.
  - [ ] Evaluate background asset streaming for large mods. Check for stalls
    and missing artwork on the first frame after a screen or level change.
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
- [ ] Add repeatable simulation benchmarks for actor ticks, movement and
  collision in 2D and 3D, line of sight, hitscan traces, and actor creation
  and removal. Include dense monster scenes with pickups and missiles, plus
  complex multi-level geometry. Fix seeds and starting state, separate map
  setup from timed work, and report repeated timings and operation counts.
- [ ] Find work that is repeated for nothing before players do. It hides on maps larger than the ones we test, as the
  conveyors of *Eviternity II* MAP01 did, so look for it with tools:
  - [ ] Let `dev world-sim` and `dev actor-sim` report the mean and the slowest tic, split by the parts of a world tic:
    player, actors, monster actions, scrollers, pushers, planes and lights.
  - [ ] Run every map of the local WADs for some seconds without a window and list those whose tics take more than a
    quarter of the 28.6 ms they have, slowest first.
  - [ ] Count position queries, sight checks and lines looked at per tic. Unlike times, counts are the same on every
    computer, so a test can cap them as the [allocation test](../crates/engine/tests/allocations.rs) does.
  - [ ] Generate a map with thousands of scrollers, pushers, tagged sectors and lights, and check that twice as many
    cost about twice as much.
  - [ ] Describe in the [developer tools](developer-tools/tools.md) how to sample a release build with `perf` or `gdb`.
- [ ] Above ~15k monsters, performance starts degrading. Start conceiving
  a way, or ways, to prevent this too. Hint: theone.wad will never worth
  it, as an independent benchmark has shown to me.
- [ ] Check if rendering can "learn" from UZDoom - Helion has inherent visual glitches in places like hg.wad MAP06.

## Documentation maintenance

Record unrelated stale claims here with a link and evidence or a question to
resolve. Remove each item once corrected. See [Keeping documents true](engineering-standards.md#keeping-documents-true).

- [ ] The [public crate list](../public/docs/README.md#crates) calls the app
  `redlink-app`. Its [manifest](../crates/app/Cargo.toml) names it `redlink`.
  Flag this for the owner who maintains the public docs.

## Contributor workflow proposals

These are follow-up tasks. Current verification, review and commit rules still apply.

- [ ] Define verification tiers by affected subsystem and regression risk in
  [Verification methodology](verification.md).
- [ ] Automate the staging step of the [commit workflow](../AGENTS.md#commits),
  without disturbing other staged or unstaged work. The owner still reviews
  each commit.
- [ ] Shorten distant TODO entries to the outcome, prerequisites and a link.
  First move investigations, with their sources and measurements, to records
  linked from the [research index](research.md).
- [ ] Separate lasting rules in the [engineering standards](engineering-standards.md)
  from contributor procedure and milestone scope. Keep one copy of each rule
  and update inbound links.

## Parking lot

These are directions, not scheduled work. Move an item upward only when a
concrete need and its prerequisites justify design work.

- [ ] Add Woof as technical reference.
- [ ] Decide whether a saved game keeps the compatibility flags and ghost monsters it was played with. A game would go on
  under its own rules, but loading would override the player's choice. It needs a new save format number.
- [ ] Fix the simulation at the classic 35 tics a second and drop `SimulationRate`: play only ever uses
  `SimulationRate::DEFAULT`. Movers would count in tics, as the original does. Tests that
  run lights, pushers and movers at other rates would go.
- [ ] Narrow the public API of `World`: the app's cheats and the developer tools still reach in through `level_mut()`
  and `body_mut()`. Give each caller an operation of its own, following the Rust library API guidelines.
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
- [ ] Extend [map support](architecture/game-content.md#current-support-and-failure-behavior)
  beyond Doom binary maps. Use the detected Hexen encoding or UDMF namespace
  to select and implement the appropriate action rules (Sonic.wad MAP27 is a
  Hexen test case). The existing per-WAD Doom 1.9/Boom choice has separate
  [known gaps](#later-scripting-and-boom).
- [ ] Track the [MBF2y draft](https://github.com/doom-cross-port-collab/mbf2y)
  and revisit it when mods require it.
- [ ] Evaluate ZDoom resource definitions alongside PK3 support. Cover
  `SNDINFO` and `SNDSEQ` for sound, `TEXTURES` and `ANIMDEFS` for images,
  `LANGUAGE` for strings, `GLDEFS` for lighting, and `SBARINFO` and `MENUDEF`
  for HUDs and menus. Verify individual features before using *MyHouse.pk3*
  as an end-to-end target.
- [ ] Data-driven game definitions.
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
- [ ] Controller and accessibility expansion.
- [ ] Multiplayer after simulation ownership and determinism are established:
  co-op, deathmatch and the chat line.
- [ ] Support press release versions.
- [ ] Evaluate ZDoom `MAPINFO` and `ZMAPINFO` for campaign and engine settings
  beyond UMAPINFO.
- [ ] ACS, the compiled map scripts of Hexen and ZDoom, step 4 of the [long-term target](compatibility/status.md#long-term-target). Decided on 2026-12-30: it belongs in Redlink's workspace as its own crate, `redlink-acs`, not in Bloodstone, which knows nothing about Doom. See [crate boundaries](plans/mod-integration.md#crate-boundaries-to-evaluate).
  - `redlink-acs` loads and runs the bytecode, and its tests use a small game of their own. The engine carries out what scripts ask for. Where ACS and ZScript call each other, Redlink passes the call between `redlink-acs` and Bloodstone.
  - [ ] First, load maps in Hexen's format.
  - [ ] Then line specials with arguments, and thing IDs, which scripts use to find things.
  - [ ] Then Hexen's original instructions, including scripts that wait, and saving and loading them mid-run.
  - [ ] Then ZDoom's additions to the bytecode and its functions.
  - Raven's compiler `acc` can build test scripts as a separate program; its `-h` option writes bytecode for Hexen. No license file was found, so take no code, tables or `.acs` headers from it.
- [ ] ZScript, the last and largest step of the
  [long-term target](compatibility/status.md#long-term-target), through *Bloodstone*: a ZScript
  implementation in Rust, in its own repository under GPL-3.0-or-later. Decided on 2026-12-29.
  - [ ] If possible, detach the entirety of Bloodstone from running when a non-ZDoom WAD is loaded.
  - Bloodstone proper starts after `v1.0.0`. Preparing Redlink and early work on Bloodstone may start before.
  - It reproduces the behavior of UZDoom's compiler and virtual machine without translating their
    code. A JIT is possible later, if speed needs it, but not planned. Code under MIT or Apache-2.0 may be reused with credit.
  - It knows nothing about Doom: Redlink registers its engine functions by name, and Bloodstone's
    tests use a small game of their own. Few changes then need a commit in both repositories.
  - [ ] Prepare Redlink, which DECORATE needs too: actor classes and actions added at load time,
    one [spawning path](plans/mod-integration.md#evaluate-spawning-first) and PK3 loading.
  - [ ] Share the ownership of script objects with Bloodstone, as recommended on 2026-12-30: Redlink keeps the fields its own code uses, such as an actor's health, and Bloodstone keeps each object's identity, class and the fields a mod adds. Objects that only scripts use need nothing from Redlink.
    - [ ] Measure this first, with a small prototype, before Bloodstone builds classes on it: how much slower does a script read `health` from Redlink than a field Bloodstone keeps? UZDoom reads both straight from memory, and being faster than UZDoom is Bloodstone's goal. If it costs too much, reconsider the split.
    - [ ] Link each actor to its script object, and tell Bloodstone when Redlink removes the actor, so that scripts' references to it become null.
    - [ ] Save and load both halves of an object together.
  - [ ] Decide whether Redlink ships UZDoom's ZScript library, which mods inherit from, unmodified
    as data. It would need an exception in the
    [provenance rules](engineering-standards.md#source-and-asset-provenance).
  - Existing Rust parsers. Bloodstone grows its own, with credited parts of the first:
    [zscript_parser](https://github.com/UZDoom/zscript_parser) (MIT, active) and
    [DoomFront](https://github.com/jerome-trc/viletech-2022/tree/master/crates/doomfront)
    (MIT or Apache-2.0, stalled; also reads DECORATE).
  - Maybes, other Rust projects to read for ideas on ZScript and further GZDoom features:
    - [DoomLS](https://github.com/jerome-trc/doom-ls) (MIT or Apache-2.0, archived): an unfinished
      pass that resolves names in ZScript, the step after parsing.
    - [rust-gzdoom](https://github.com/ppolych/rust-gzdoom) (no license file found, so take no code):
      an early port with a Vulkan renderer, dynamic lights and a parity checklist. No ZScript.
    - [gzdoom-rs](https://github.com/nlively/gzdoom-rs) (no license file found, so take no code):
      a scaffold and a plan for porting GZDoom in phases.
- [ ] Re-think threading before attempting to make the experimental
  `wasm32-unknown-unknown` browser build work. The current threading model is
  incompatible with the browser target; design and verify a browser worker or
  executor approach before restoring WebAssembly as a supported target.
- [ ] Fix the browser build: `cargo check -p redlink --target
  wasm32-unknown-unknown` fails in `web/mod.rs` (`window` is unresolved) and in
  `window/mod.rs` (a startup tuple is dereferenced). Seen at `06c0ce8` and
  later; the workspace check builds only native targets, so it passes.
- [ ] Should I support other source port features? hg.wad employs Doom Legacy effects.
- [ ] Evaluate different step/torque/etc algorithms or setups, and if these don't apply, find out, why these can behave differently across ports.
- [ ] Evaluate whether Redlink should be a "plugin port"? Loading mods real-time?

## Unhinged ideas for the very far future

- [ ] Integration of outer software via modding and engine APIs.
  - [ ] Reading data of other games like Qud-in-Doom
  - [ ] Spotify?
- [ ] Build a standalone game with its own frontend using Redlink's libraries
  independently of the Redlink app.
- [ ] A save file format setting: plain JSON as now, or a compact format yet to be chosen.
- [ ] If possible and makes any sense, have first-order support for Jimmy's Jukebox.
- [ ] Nintendo 3DS (`armv6k-nintendo-3ds`, Rust Tier 3): a separate small program that reuses the game logic from `redlink-engine` with its own software renderer, input and sound, since neither winit nor wgpu supports it. First find out whether the engine builds for it, fits in 128 MB of RAM and holds 35 tics per second.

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
