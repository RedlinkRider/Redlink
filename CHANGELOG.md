# Changelog

## Unreleased

- Browse compact Options categories with up to 25 visible rows, a gold
  selection, and a full-height DOORTRAK scrollbar. Keybindings, Mouse, and
  Controller have top-level pages, and each setting appears in one category.
  Video includes field of view, which sets the horizontal view at 4:3 and
  keeps Hor+ on wide displays.

### Features

- Type a player name under Options > Player Settings. Nothing uses it yet.
- Switch the frame rate on or off under Options > HUD. The choice is kept
  between runs and shared with F12.
- Show the level's time, and its monsters, items and secrets, in the automap's
  top right corner with Options > Map > Show Stats, and switch the map's title
  there too. The title now stands just above the mini HUD instead of on top of
  it.
- Remove the `DEBUG: F12` label from the screen. F12 works as before. `NOCLIP`
  now stands above the frame rate, and each line moves up when one above it is
  off.
- Mark the Keybindings, Controller and Audio pages as coming soon.
- Keep settings between runs in `redlink.cfg` in the platform's
  configuration folder, or in the file `--config` names: mouse speed,
  messages, view size, gamma, always run, the screen melt, vertical sync,
  field of view and every compatibility switch.
- Switch on blocklink misses under Options > Compatibility to make movement
  checks miss wide monsters centred more than 32 units beyond the mover's
  box, as the original does. Off by default, as in Helion.
- Switch the hall of mirrors on or off under Options > Compatibility. It is on
  by default, as in the original: where a map draws nothing, as on a wall
  without a texture, the view keeps what earlier frames left there.
- Set gamma correction under Options > Video, off or at one of four levels,
  as F11 does.
- Turn vertical sync on or off under Options > Video. It is on by default,
  so frames wait for the display's refresh; off draws as fast as the game
  can.
- Change six compatibility switches under Options > Compatibility. A short
  description explains the selected switch. Changes apply for the session,
  and the ghost monster switch shares its value with F12.
- Enable fast monsters with `--fast` and monster respawning with `--respawn` at any skill.
- `redlink dev actor-sim TICS --at X,Y` starts player one there instead of
  at its start, taking the `IDMYPOS` message as pasted.
- `--god` keeps player one alive in `redlink dev actor-sim` and
  `redlink dev frame-stats`, so a fight goes on, and both count the
  missiles in flight.

- `redlink dev snapshot OUT.png --at X,Y` draws one view of a map to a PNG
  without a window, falling back to a software adapter. `--at` also takes
  the `IDMYPOS` message as pasted. `--tics`, `--cross` and `--use` first
  run tics and trigger lines, in order, before the view is drawn.
- `redlink dev view-coverage` renders sample views of one map, or of every
  map, and reports those with pixels that no surface covers. Each position can
  be passed to `redlink dev snapshot --at`.
- Show the free-flight camera's position, height and angle on screen in
  decimal while it flies, as `x,y,z=(X,Y,Z) ang=DEGREES`, ready to paste
  into `redlink dev snapshot --at`.
- Open at the title screen and cycle its pages as the original does, without
  the demos; any key opens the menu, and `--warp` or `--skill` starts a game
  at once.
- End the game from Options or with F7, after the original's confirmation,
  and return to the title screen.
- Count up the intermission's kills, items, secrets and time as the
  original does, with Doom's and Doom II's par times.
- Animate Doom's episode maps at the intermission, splat the finished
  levels and point at the next one.
- Type out the finale's story text over its flat, then show Doom's end
  picture or the bunny scroll.
- Roll Doom II's cast call after MAP30, each monster and the player
  walking, attacking and dying on Attack or Use.
- Add a compatibility column to the debug menu (VILE GHOSTS, SLIDE SNAGS,
  CORPSE SLIDE, PIERCE FLATS). The menu has three columns with descriptive
  labels; the last wraps below the others on screens too narrow for three.

- Download Linux and Windows x86-64 builds from the Actions run for each
  version tag. The archives include a sample configuration and are retained
  for seven days.

### Fixed bugs

- Keep monsters, sectors, lights and animations running with
  `--dev-free-flight`, which froze the world for the whole session. The new
  `--dev-freeze` switch does that on its own.
- Explode plasma, rockets and fireballs where they hit a lower wall. They
  climbed steps of up to 24 units and exploded on the upper edge, as in the
  original; Helion stops them too.
- Keep a bullet puff where a shot grazes a lower wall, instead of moving it up
  to the raised floor behind.
- Let Arch-viles raise Demons, Spectres, Cacodemons, Barons of Hell, Hell
  Knights, Arachnotrons, Mancubi and Revenants, which stand up through their
  own frames as in the original.
- Play the short techno floor lamp's fourth frame, light the pile of skulls
  and candles at full brightness, and stop the Chaingunner from glowing between
  bursts. Cacodemons fire from afar as often as in the original.
- Show the Arch-vile's healing frames from every side. A sprite rotation now
  always comes from the newest WAD that names it, and a frame that lacks one
  rotation shows another of its own instead of the monster's first frame.
- Make barrels explode when shot, crushed or caught in a blast. They hurt and
  push the player and monsters around them and set off other barrels.
- Keep a player caught under a crusher on the floor, with the view above it.
  The body was pushed through the floor, so a crushed player saw the map from
  below.
- Carry a dead player up with a rising lift or floor. The view sank through
  the floor until the lift stopped.
- Keep flying monsters and exploding missiles above the floor when a ceiling
  comes down on them.
- Load maps with very many SEGs, in seconds instead of up to minutes, and
  maps with many pillars in one BSP leaf, which never finished loading.
- Draw monsters, items and decorations with the palette's own colours, not
  brightened a second time. They looked washed out beside the walls, most of
  all under the pain, pickup and suit tints or with gamma correction.
- Return to the menu with its pictures intact when a new game's map fails to
  load, instead of stopping with a screen sprite error.
- Check moving actors and shots only against actors linked to the blocks
  they touch, instead of every actor, so fights with thousands of awake
  monsters stay fast.
- Load a PLAYPAL or COLORMAP with stray bytes after its last table, as
  nuts.wad has, and ignore them as the original does.
- Check sight, shots and line crossings only against lines in the blockmap
  blocks the trace passes through, instead of every line in its bounding
  box, and stop a sight check at the first line that blocks it.
- Centre a status bar wider than 320 columns, such as a widescreen STBAR,
  so its fields line up with the numbers, arms and face drawn over it.
- Tile the border flat beside the status bar and around a reduced view at
  the page's scale, as every other tiled flat is, instead of one texel per
  screen pixel. Its tiles, and the loading screen's, start at the page corner.
- Draw a masked middle texture down to its side's own floor, and up to its
  own ceiling, when that side draws no lower or upper wall, and past them
  where the eye is beyond them, as the original does. Force fields such as
  Eternal Doom MAP28's no longer vanish.
- Keep the floor and sky on both sides of a pillar corner standing in a BSP
  leaf. Holes beside pillars in Eternal Doom MAP31 are gone.
- Draw floors and ceilings out to their walls. Thin gaps and missing wedges
  along walls, as in Eternal Doom MAP28, are gone.
- Draw the parts of a BSP leaf that none of its walls faces, or that a wall
  cuts off, with the sector around them, found from the linedefs. Strips of
  floor no longer go missing or float at another sector's height, as they did
  in Frozen Time, Eternal Doom and SOS_Boom.wad.
- Change the flat of a whole floor when a BSP leaf draws it in several parts.
- Stop drawing floors and ceilings outside the map. Without clipping, stray
  ones floated in the rock around the rooms.
- Carry the floor or ceiling on past steps without a texture, as the original
  does, instead of leaving a hole shaped like the step, as under the force
  field in Eternal Doom MAP31. An invisible barrier that hangs loose in a room
  no longer covers what lies behind it with its own floor, as in MAP28.
- Close the pinholes along the edges where floors, ceilings and walls meet, in
  every map. Single pixels no longer flicker there as the view moves.
- Continue a room's ceiling across an opening to a higher ceiling or sky that
  the original never shows, as its steps have no texture and rise too far. The
  patches in the ceilings of Eternal Doom MAP28 are gone.
- Keep the floor of a pit with untextured walls from spreading under the room
  around it, as in Eternal Doom MAP12 and MAP31.
- Draw the floor and ceiling of the room around a force field's free-standing
  lines where the field's own planes are out of sight or have moved away, as
  the original shows them. Three holes in Eternal Doom MAP28 are gone.
- Draw masked middle textures that overlap in one plane in the original's
  order instead of letting them flicker through each other. A switch in
  Eternal Doom MAP28 no longer vanishes into the wall texture behind it.
- Apply damage, pickup and radiation suit palette changes to the whole automap.
- Keep fake force fields and other masked middle textures hung past their
  sector's planes from vanishing as the player approaches: view culling now
  bounds them by where the texture hangs.
- Draw transparent texels of a wall texture as palette index 0 on one-sided
  lines and upper and lower spans, as the original's composed textures do,
  instead of leaving holes into the void. Only two-sided middle textures cut
  them out.
- Draw fake force fields: a masked middle texture is no longer clipped at a
  floor or ceiling that looks the same on both sides of its line, so a
  self-referencing sector's texture hangs its full height as in the
  original.
- Pick up items by walking into them where the body cannot go, as at a key
  in a niche behind a high step: the original touches items at the
  position a move tries before it tests the walls.
- Draw the loading screen of a game started from a level with the plain
  palette, not the pain or pickup tint the level had.
- Stop the player at passages exactly as wide as its body, as the original
  does in practice; hugging a wall let it squeeze in.
- Move the mini HUD (screen size 11) to the bottom-left corner, where game
  messages no longer cover it.
- Pick up a key from beside its ledge, as any item within reach of the
  player's feet and body; keys were taken only from their own sector.
- Tile the finale text's flat across the whole of a wide screen instead of a
  pillarboxed 4:3 page.
- Tint the sky's edge caps with the pain, pickup and suit palettes, gamma and
  the fixed colormaps, as the rest of the sky, so looking up keeps the tint.
- Draw the walls of sectors that only a boss death moves, such as E1M8's
  star once the barons die; they were left out because they start closed.
- Lift corpses and items with a rising floor instead of letting it swallow
  them.
- Stop shots at the floor or ceiling they are aimed into, with the puff
  there, instead of at the foot of the next wall; the
  `shots_pass_through_planes` compatibility flag, in the debug menu,
  restores the original's behaviour.
- Keep bullet puffs where they hit a step's lower or upper texture,
  instead of lifting them to the step's top or pushing them under the lower
  ceiling.
- Keep the border flat beside the status bar on wide screens while the
  automap is open.
- Show the monsters the boss cube brings that the map never places, and
  their missiles, which were invisible but still solid.
- Centre the title, intermission and finale screens in black bars on wide
  screens instead of stretching them or leaving them at the left edge.
- Show the revenant's, arch-vile's and arachnotron's walking frames, which
  their lumps store as mirrors of other frames.
- Count kills of monsters spawned in play, such as the boss cube's, so the
  kill percentage can pass 100% as in the original.
- Let shots and autoaim miss a monster whose centre lies in a blockmap block
  the shot never crosses, as the original does; the `blockmap_hitscan_miss`
  compatibility flag turns it off.
- Split fast missiles' moves as the original does, so fireballs no longer
  skip thin walls when flying east or north; flying west or south they
  still may, as in the original, unless `positive_moves_split_only` is off.
- Melt from the loading screen into the new game instead of briefly showing
  the menu or title screen again first.
- Show the loading screen of a new game at once, instead of a black screen
  while the WADs are mounted again.
- Show the loading screen while the engine starts up to the title screen
  too, without a map name, instead of an empty window.
- Draw only the running game's own art on the loading screen: Doom no longer
  shows Doom II's spawn cube, and flies an imp fireball over its border flat
  instead. A status bar face now glances around between the skulls, and the
  items stack by their sizes so none covers another. When a tall logo leaves no
  room below it, the face and skulls are drawn over the centred logo instead of
  off the screen.
- Draw the level once more after its exit is taken, so the exit switch shows
  flipped and the intermission melts in from it, as in the original.
- Let the dead player's body slide on off a step as monster corpses do, as in
  the original, behind the `corpses_slide_off_steps` compatibility flag.
- Let short wall-slide traces meet walls beyond their ends, as the original
  does, behind the `slide_traces_whole_lines` compatibility flag.
- Align the automap grid to the map's `BLOCKMAP` origin, as the original does,
  instead of guessing it from the map's bounds.
- Fire shots and missiles where the player looks when autoaim finds no
  target, as Helion does with free look, instead of always level.
- Let monsters telefrag on MAP30, as the original does: a boss cube's monster
  or a teleporting monster kills whatever stands where it lands, the player
  too. The `monsters_telefrag_on_map30` flag turns it off.
- Select and click menu rows wherever the mouse is across the screen, not only
  over their labels.
- Centre the debug menu's columns with as much room on the left as on the right,
  where they sat flush against the right edge, and set the labels in the
  middle of their stripes.
- Look up each game's own strings only, so Doom no longer finds Doom II's
  finale texts, quit messages or cast names, nor TNT Plutonia's.
- Explode rockets, plasma and fireballs fired point-blank into a wall half a
  move ahead, as the original does, instead of inside the shooter, where the
  player could not see the explosion.
- Let the boss brain's spawn cubes fly on along a floor or ceiling they reach,
  as the original does, instead of exploding there without bringing their
  monster.
- Refuse `--file` with the shareware IWAD, as the original does, instead of
  playing other games' maps on it.

### Architecture

- Skip things outside the view in groups, which prepares the sprites of maps
  with thousands of things about three times as fast.
- Expose the checked Doom-to-renderer camera conversion as `CameraPose::from_map`
  for the app, developer snapshots, and library users.

- Mount the launch WADs and find the palettes, colormaps and texture
  definitions in `redlink-resources` rather than the app, so tools outside the
  app load a game the same way. The engine loads a level from them
  (`RuntimeLevel::load`) and reports which walls scroll.
- Turn decoded resources and the CPU scene into the renderer's upload format
  in `redlink-render` (`SceneAssets`, `Renderer::upload_map_scene`), not the
  app.
- Draw without a window: a headless renderer, falling back to a software
  adapter, and screenshots read back from any renderer.
- Add `redlink-samples` with a short example that loads a map through the
  public resource API and an example that renders a player start view to a PPM.
  Workspace checks compile the examples without running them.
- Gather the developer tools in a new `redlink-devtools` crate: the IWAD, GPU,
  map geometry and actor simulation reports and the frame statistics. It uses
  only the libraries, and `cargo xtask check` fails if it depends on the app,
  winit, `redlink-input` or `redlink-ui`. `--inspect-map-geometry` now prints
  its report on standard output.
- Find nearby lines, step actors and walk a shot's blockmap blocks without
  allocating: a world tic without shots makes no heap allocation, and one
  with shots at most 4, down from 29.
- Check that the world tic is deterministic: a test runs the same world twice
  and names the first field that differs.
- Cap the allocations of a warmed-up world tic at today's worst, 29, with a
  counting allocator in its own test binary, to lower toward zero.

### Breaking changes

- Cull scene clusters on the GPU by default where the device can draw them
  indirectly; the CPU culls otherwise.
- Launching without `--warp` or `--skill` shows the title screen instead of
  starting in the first map.
- Developer tools run under a `dev` subcommand: `redlink dev iwad`,
  `dev gpu`, `dev map-geometry`, `dev actor-sim TICS` and
  `dev frame-stats [--turn]` replace `--inspect-iwad`, `--inspect-gpu`,
  `--inspect-map-geometry`, `--inspect-actor-sim`, `--frame-stats` and
  `--frame-stats-turn`. Game options work before or after `dev`.
- `--noclip` is now `--dev-free-flight`, since noclip names the `IDCLIP`
  cheat.
- The developer tools and `--dev-*` switches sit behind the default
  `devtools` feature; `--no-default-features` builds the game without them.

## v0.7.0

Released on 2026-12-10.

Rebuilds the player's movement on the original's 35 Hz tic, and adds the
remaining Doom and Doom II weapons and monsters, the classic palettes and
screen effects, most cheats, and the original menus and texts.

### Features

- Move the player once per 35 Hz tic with classic thrust, friction, stop
  speed and gravity, and draw the view between tics.
- Bob the view and the ready weapon, squat on hard landings and ease up
  after steps.
- Turn and move with the arrow keys, run with Shift and strafe with Alt,
  through the original's tic commands.
- Sink a dead player's view and turn it toward the killer.
- Add the fist, chainsaw, shotgun, super shotgun, chaingun, rocket
  launcher, plasma rifle and BFG9000, with weapon pickups and switching.
- Add Doom II's heavy weapon dude, hell knight, Wolfenstein SS,
  arachnotron, mancubus, pain elemental, revenant, arch-vile, Commander
  Keen and boss brain.
- Let demons, spectres, cacodemons and barons bite and claw, lost souls
  charge, and cyberdemons and spider masterminds attack.
- Run the boss deaths of Doom's boss maps and Doom II's MAP07.
- Make monsters fast and let corpses rise again on Nightmare.
- Crush corpses into gibs, and raise gibs as ghost monsters.
- Float flying monsters toward their targets.
- Spawn teleport fog, and let the player telefrag.
- Add `IDDQD`, `IDFA`, `IDKFA`, `IDCLIP`, `IDSPISPOPD`, `IDCHOPPERS`,
  `IDMYPOS`, `IDBEHOLD`, `IDMUS` and `IDDT`.
- Tint the view with PLAYPAL's damage, pickup and radiation suit palettes.
- Apply the invulnerability and light amplification colormaps.
- Draw spectres and an invisible player's weapon with fuzz.
- Add five gamma levels on F11.
- Melt between screens as the original's wipe does.
- Light the weapon by its sector and the extra light of weapon flashes.
- Keep the full brightness of lamps, power-ups and other bright things.
- Shrink the weapon with the view.
- Animate the status bar face, show the ready weapon's ammo and light the
  owned weapons.
- Count secret sectors and show the secret percentage at the intermission.
- Close and open the timed door sectors.
- Show the map title and the original's messages on the automap, with the
  computer area map and its grey unseen lines.
- Add the Options page, with Messages, Detail, Screen Size and Mouse
  Sensitivity.
- Add the Read This help screens and the quit confirmation with the
  original's quit messages.
- Add F1, F5, F8 and F10 as in the original.
- Hold the original game strings in language data, with each IWAD's map
  titles, finale texts, cast names and quit messages.
- Recognize TNT and Plutonia, and identify IWADs by checksum, then file
  name, then contents.
- Add always-run, field-of-view, HUD size, screen melt and ghost monster
  items to the debug menu.

### Fixed bugs

- Collide and slide as the original's square bodies, against walls and
  things.
- Block bodies with solid things whatever their heights.
- Hit things across their whole square body.
- Halve damage to the player on I'm Too Young To Die.
- Stop the chainsaw from pushing what it cuts.
- Count the full damage taken after armour for the red flash.
- Hurt on damaging floors on the level clock, and spare the player in the
  exit sector.
- Apply the arch-vile and lost soul damage reactions.
- Lower the weapon at once when the player dies.
- Load the next map after a numbered-map finale.
- Match the automap's reopening, centre point and zoom keys.
- Hide the weapon behind the automap.
- Keep the sky from repeating mirrored beyond its edges.
- Reset the palette when a level ends or a new game loads.
- Keep the menu and function keys on the intermission and finale.

### Architecture

- Add compatibility flags to the profile, documented in
  `docs/compatibility-flags.md`.
- Keep the default key bindings in one table.
- Audit player feel against the original source in
  `docs/vanilla-feel-audit.md`.

### Breaking changes

- F12 opens the debug menu instead of F3, which stays free for the
  original's load key.

### Known limitations

- There is no sound, music, saving or loading, and settings last only for
  the run.
- The game starts in a level: there is no title loop, so End Game and F7
  do nothing yet.
- The finale shows only its end picture, without the story text, the bunny
  scroll or the cast call.
- The intermission shows its tallies without counting up, par times or
  animated maps.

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
