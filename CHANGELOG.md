# Changelog

## Unreleased

### Features

- F1 opens the help screens, F5 toggles the detail level and F10 asks to
  quit, returning to the game on no, as in the original.
- The Options page opens from the main menu, with working Messages and
  Detail entries and Screen Size and Mouse Sensitivity sliders; Detail
  reports its level but changes nothing.
- Read This shows the game's help screens over black, filling wide screens
  with wide art, and Doom II's main menu drops the item as the original does.
- Quit Game asks for confirmation with one of the game's original quit
  messages, as Doom and Doom II each do.
- Map titles read as the original's, with their level prefix, and TNT and
  Plutonia are recognized and show their own map names.
- IWADs are recognized by the checksum of a known release, then by their
  classic file name, as the original does, then by their contents.
- Game strings come from a language data file holding the original texts
  under their source names, including the finale texts, cast names and quit
  messages; the Nightmare and shareware prompts now read as
  the original's.
- Timed door sectors work: type 10 closes after 30 seconds and type 14
  opens after five minutes.
- Secret sectors count when the player stands in them, and the intermission
  shows the secret percentage.
- Turn game messages off and on with F8, as the original does, for the run.
- Toggle power-ups with `IDBEHOLD`, and answer `IDMUS` with the original's
  messages; the music itself waits for sound.
- Add `IDCHOPPERS` and `IDMYPOS`, and refuse cheats on Nightmare as the
  released executables do, behind the `nightmare_refuses_cheats` flag.
- Walk through walls and things with `IDCLIP` or `IDSPISPOPD`, as the
  original's no-clipping cheat does.
- Reveal the whole map and then every thing with `IDDT` on the automap,
  the player included, and show unseen lines in grey with the computer area
  map.
- The automap marks its centre with a grey point and opens centred on the
  player again, and zooming no longer cancels the whole-map toggle.
- Show the map title on the automap, and the original's follow, grid and
  mark messages.
- Show the ready weapon's ammunition in the status bar's large counter.
- Melt the old screen away column by column when the game changes screens,
  starts or restarts a level, as the original's wipe does. The debug menu
  turns it off.
- Shrink the weapon with the view and keep it inside a reduced view.
- Step through five gamma correction levels with F11, with the original's
  messages. The level lasts for the run.
- Draw spectres and an invisible player's weapon with the original's fuzz:
  a darkened, shimmering copy of what is behind them.
- Turn the view grey under invulnerability and bright under light
  amplification, blinking as either runs out. The sky keeps its colours as
  in the original, behind the `sky_unaffected_by_invulnerability` flag.
- Tint the view with PLAYPAL's own palettes instead of overlays, chosen as
  the original does: red for damage and a fresh berserk, gold for each
  pickup, green for the radiation suit.
- Light the weapon by the player's sector, and brighten the world and the
  weapon with the extra light of a weapon flash.
- Draw lamps, torches, power-ups and the blinking key and armour frames
  at full brightness, as the original's bright spawn states are.
- Slide along walls as the original does: corners catch the body, walls
  slow it, and it steps along one axis past things. The smooth slide stays
  behind the `classic_wall_sliding` compatibility flag.
- Walls meet the player and monsters as square boxes, as in the original:
  bodies keep further from diagonal walls and catch on door jambs.
- Solid things and monsters block the player and monsters whatever their
  heights, as in the original; the `infinitely_tall_things` compatibility
  flag turns this off.
- A chainsaw hit pulls the player forward, and the rocket launcher and BFG
  fire from ready only on a new press, as in the original.
- The player stops a tic later, as in the original, and a push still moves
  them during the pause after a teleport.
- Damaging floors hit on every 32nd tic of level time, and no damage can
  kill the player in an exit sector, as on E1M8 in the original.
- A dead player's view sinks to the floor and turns toward the killer, and
  the body slides with the hit's momentum, as in the original.
- A ready weapon sways as the player moves and is drawn smoothly between
  tics.
- The view bobs as the player moves, as in the original, and stays clear of
  the ceiling.
- The player falls with classic per-tic gravity, the view squats on hard
  landings and eases up after stepping onto a ledge, and the eye height is
  drawn between tics.
- Add always-run and field-of-view settings and a HUD size item to the
  debug menu (F12), laid out in three equal columns that widen on wider
  screens and stay on screen on 4:3.
- Draw the player's view between tics, so walking is smooth at any frame
  rate; mouse turning still applies at once.
- The player moves once per 35 Hz tic with classic thrust, friction and
  stop speed: walking and running differ, momentum carries, and a released
  player slides to a stop. Gravity, view bob and mouse timing follow.
- Arrow keys move and turn, Shift runs and Alt strafes, building the
  original's tic commands; the keys sit in one default binding table. The
  player does not use the commands yet.
- Hitscans and autoaim test the whole square body of a thing, as modern
  ports do; the original's diagonal test is a documented, unbuilt flag.
- Players, monsters and missiles collide as the original's square bodies,
  not circles, so corners touch and sliding follows the square's sides.
- Compatibility flags join the profile, with `docs/compatibility-flags.md`
  documenting each quirk switch, its default and the original behaviour.
- The red damage flash counts the full damage taken after armour, even
  beyond the health left.
- Standing in the exit damage sector turns god mode off, as in the original.
- A lost soul shot while it charges is hurt but flinches no more, so it
  keeps charging as in the original.
- A hurt arch-vile always turns on its attacker, and no monster turns on an
  arch-vile that hurt it, as in the original.
- The player takes half damage on I'm Too Young To Die, thrust included.
- The chainsaw no longer pushes what it cuts, so it stays locked on as in
  the original.
- The player now telefrags shootable monsters standing on a teleport
  destination, and decorations no longer block it. Damage of 1000 or more
  gets through god mode and invulnerability.
- Leaving a numbered-map finale that leads to another map now loads that
  map instead of replacing the loading screen with the end screen.
- The weapon drops at once when the player dies, even mid-shot, as the
  original does.
- The debug menu is tighter, sits on the load and save slot stripes, and
  shows the version as its title. F12 opens it, as the top right corner
  says, so F3 stays free for the original game's load key.
- Floating monsters rise and sink toward a nearby target and float over
  ledges too high to step. Monsters aim up to 45 degrees off against an
  invisible player or a spectre.
- Spawn teleport fog where the player or a monster teleports from and in
  front of where it arrives, and where a Nightmare corpse lay and rises.
- Closing doors and other moving sectors crush corpses into gibs and crush
  away items monsters dropped. Arch-viles raise gibs as ghost monsters,
  which hitscans pass through, as in the original; the debug menu's
  `GHOST MONSTERS` item turns this off so gibs rise whole, as in Boom.
- Pick up the shotgun, chaingun, rocket launcher, plasma rifle, BFG9000,
  chainsaw and super shotgun with their classic ammo, half as much when a
  monster dropped them. Killed shotgun guys drop their shotgun. The status
  bar's arms panel lights the weapons owned.
- Punch with the fist, ten times as hard after picking up a berserk, which
  also changes to the fist. Fire the shotgun, chaingun, rocket launcher,
  plasma rifle and BFG9000, cut with the chainsaw, which pulls the player
  toward what it cuts, and blast with the super shotgun's 20 pellets.
  Player missiles autoaim like bullets; rocket splash also hurts the
  player who fired it, and the BFG9000's explosion sprays 40 tracers from
  the player that hit the monsters ahead. Change weapons with the number
  keys 1 to 7; the player changes to a weapon picked up for the first time, to one
  whose ammo was picked up after running out, and to the best weapon with
  ammo when the one in hand runs dry.
- Make monsters fast on Nightmare, as in classic Doom: demons and spectres
  run, bite and flinch twice as fast, and monster fireballs fly at 20 units
  per tic. Monster corpses may rise again at their map spot after lying
  12 seconds, unless something stands there.
- Redden the view when the player is hurt, by how much damage they took
  recently, fading over up to three seconds as in classic Doom.
- Add the `IDDQD` god mode cheat: it restores full health, keeps the
  player from taking damage and lasts into the next map.
- Add the `IDFA` and `IDKFA` cheats with their messages: every weapon,
  full ammunition and blue armor, and with `IDKFA` every key. Weapons the
  edition lacks are never selected: the super shotgun outside Doom II,
  and also the plasma rifle and BFG9000 in shareware.
- Animate the status bar face: it glances around, bloodies as health
  drops, turns toward whoever hurt the player, says ouch on a heavy hit,
  grins at a new weapon, rages while firing, and shows the god mode and
  death faces.
- Demons and spectres bite the player in reach. Cacodemons bite and barons
  of Hell claw in reach, and throw their fireballs from afar.
- Run the classic boss deaths: killing the last baron on E1M8 or spider
  mastermind on E4M8 lowers the floors tagged 666, the last cyberdemon on
  E4M6 opens the doors tagged 666, and the last cyberdemon on E2M8 or
  spider mastermind on E3M8 ends the map.
- Lost souls charge: they fly at their target at 20 units per tic and ram
  the first body they meet for 3 to 24 damage, stopping at walls.
- Cyberdemons fire rockets, whose explosions deal splash damage of up to
  128 to bodies in sight nearby, the player included; cyberdemons and
  spider masterminds are immune to it.
- Spider masterminds keep their chaingun firing while their target lives
  and stays in sight.
- Add Doom II's heavy weapon dude: it fires chaingun bursts while its
  target stays in sight and drops its chaingun when killed.
- Add Doom II's hell knight, a weaker baron of Hell. Barons and hell
  knights spare each other from their fireballs.
- Add Doom II's Wolfenstein SS, who fires two-shot bursts and drops a clip.
- Add Doom II's arachnotron, which fires plasma bursts while its target
  stays in sight.
- Add Doom II's mancubus, which fires three volleys of two spread fat
  shots. On MAP07, killing the last mancubus lowers the floors tagged 666
  and the last arachnotron raises those tagged 667.
- Add Doom II's pain elemental, which spits charging lost souls at its
  target and three more as it dies, while there are no more than 20.
- Add Doom II's revenant, which punches in reach and otherwise fires
  homing tracers that trail smoke, holding fire within about 260 units.
- Add Commander Keen, who hangs from the ceiling; killing the last one
  opens the doors tagged 666.
- Add Doom II's arch-vile, whose fire burns in front of its victim and
  explodes after it hurts and throws them upward. It does not attack from
  beyond about 1,100 units. A moving arch-vile raises the corpses of
  zombiemen, shotgun guys, chaingun guys, imps and Wolfenstein SS in its
  stride, healing as it does.
- Add Doom II's boss brain, which flinches when hurt. Its eyes spit cubes at
  its targets, and each cube brings a random monster out. When the brain
  dies, its room fills with falling explosions and the level ends.

### Fixed bugs

- Looking far up or down no longer shows the sky repeated mirrored beyond
  its edges: as in Helion, its top and bottom colours fill the view there.
- The weapon is no longer drawn over the automap.
- `=` and `-` zoom the open automap again instead of changing the screen
  size.
- The intermission and finale no longer keep the pickup or pain tint that
  was on screen when the level ended.
- Escape, the menu and the function keys work on the intermission and finale
  screens. Before, Escape there could close the window.

## v0.6.0

Released on 2026-12-09.

Adds classic Doom monster combat. Introduces pistol use plus broader actor
interaction.

### Features

- Add monster sight.
- Add monster sound awareness.
- Add monster chasing.
- Add monster attacks.
- Add monster damage reactions.
- Add monster death states.
- Add monster infighting.
- Let monsters teleport.
- Let monsters activate permitted lines.
- Drop clips from killed zombiemen.
- Add the pistol with classic firing.
- Add pistol autoaim.
- Show muzzle flashes.
- Show bullet puffs.
- Show blood effects.
- Show monster kill totals at intermission.
- Add `IDCLEV##` level warping.
- Show timed gameplay messages.
- Select player starts by slot.
- Add `--renderer` backend selection.
- Add the `--no-monsters` option.
- Add the developer-only `--inspect-actor-sim TICS` option.
- Load Freedoom Phase 1's fourth episode title picture.

### Fixed bugs

- Hide multiplayer-only map things in single player.
- Correct monster sprite rotations.
- Mirror paired monster views correctly.
- Honor skill requirements for teleport destinations.
- Reset player inventory after `IDCLEV##`.
- Draw maps without BSP nodes.
- Fix view-edge culling.
- Preserve full-screen scaling.

### Architecture

- Define actors with DECORATE-style states.
- Use classic action functions for actor behavior.
- Advance actor states on a seeded 35 Hz world tic.
- Run sector movers on the same 35 Hz tic.
- Separate UI composition from app input handling.
- Separate session setup from the app frame loop.
- Add optional GPU frustum culling.
- Add optional hierarchical-depth occlusion culling; CPU culling remains the
  default pending measured performance gains.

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
