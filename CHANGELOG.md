# Changelog

## Unreleased

### Fixed bugs

- Nothing plays on after a level exit when one frame covers several tics: the
  frame ends with the tic that asked for the exit, as in the original.

## v0.12.0

Released on 2026-12-26.

Boom maps can now use conveyors and voodoo dolls to time events, move entire rooms
with elevators and show deep water from above and below. Boom support remains partial.
Extended DeHackEd patches and custom translucency tables are still unsupported.

### Breaking changes

- Replace the variants of `FloorAction` with a direction, a `FloorTarget`, a speed, crushing and an
  optional `SurfaceChange`, which can describe Boom's floors, too.
- Replace the variants of `CeilingAction` likewise with `Move`, `Crush`, `RaiseAndLowerFloor`,
  `RaiseOrLowerFloor` and `Stop`.
- Replace the lifts of `PlatformAction` with `Lift`, a `LiftAction` with a `LiftTarget`, speed and
  wait.
- Add `LineAction::ChangeFloor` and `UseOutcome::FloorsChanged` for lines that change a floor
  without moving it.
- Add `LineAction::Elevator` with an `ElevatorTarget`, and `UseOutcome::ElevatorsStarted`.
- Give `LineAction::Teleport` a `TeleportAction`, and add `UseOutcome::Teleported`.
- Replace `LineAction::ScrollWall` with `LineAction::Scroll`, a `ScrollAction`, and give `RuntimeLine`
  the texture offsets of its front side.
- Add `LineAction::Friction`, `LineAction::Push` with a `PushAction`, `LineAction::TransferLight` with
  a `LitPlane`, `LineAction::Translucent`, `LineAction::TransferSky` and
  `LineAction::TransferHeights`.
- Raise the format of saved games to 2: Redlink refuses quicksaves made with v0.11.0.
- Remove `ActionFamily` and `LineAction::Recognized`: every generalized line of Boom has a typed
  action. Replace the variants of `StairAction` with a direction, a step, a speed and two switches.
- Pass `build_map_scene` one `SurfaceTraits` with the moving sectors, the changing planes, the
  scrolling surfaces, the borrowed lights and the translucent lines, and
  `MapScene::batch_materials` a flat for each plane, rather than for each floor: ceilings may change
  their flat, too.
- Add `SceneMaterial::opacity` and `SceneUpload::blend_order`, a `BlendOrder`: the renderer mixes
  translucent surfaces with what lies behind them.
- Replace `scrolling_sides` with `scrolling_surfaces`, which lists floors and ceilings, too, and no
  rates. `WallScroll` is now `TextureScroll`, an
  entry of the table that `Renderer::set_texture_scrolls` updates, and `SceneUpload` has its length.
  `SceneVertex::resolve` takes how far the texture has scrolled up.
- Pass `MapScene::batch_materials` and `MapScene::texture_scrolls` a `WaterView`, and complete the
  tables of plane heights and sector lights with `MapScene::add_deep_water` before each upload.
  `SurfaceTraits` lists the sectors with deep water, and `ThingFrame` has the view, too.
- `SceneMaterial::sky_projection` is a `SkyProjection` instead of a flag, and `SurfaceTraits` lists
  the sectors with a sky of their own.

### Features

- Open Boom's generalized doors by walking over or shooting their line, too, including locked doors
  and doors that monsters may open. Under Boom rules, a once-only line stays until it starts
  something, and a line with Boom's pass-through flag lets one press also work the lines behind it.

- Run Boom's generalized floors, ceilings, crushers, lifts and stairs, with every target, speed,
  wait, crushing and change of flat or sector type. Under Boom rules, floors and ceilings stop at
  each other, a crushing floor waits at the body it damages, and moves by the shortest texture skip
  sides without one.

- Run the numbered lines Boom added for Doom's floors, ceilings, crushers, lifts, stairs, donuts,
  doors and lights, and lower floors and ceilings to new heights by 199 to 206 and 219 to 222.
  Lines 78, 153, 154, 189, 190 and 239 to 241 change a floor's flat and sector type in place.

- Run Boom's elevators (227 to 238), which move the floor and ceiling of a sector together,
  and toggle floors between their height and the ceiling at once (211 and 212).

- Run Boom's teleporters that work as switches (174 and 195) and its silent ones (207 to 210, 268
  and 269), which keep the speed and height of what they carry. Teleporters without a tag find a
  destination in a sector without one under Boom rules, too.

- Run Boom's line-to-line teleports (243, 244 and 262 to 267), which lead from one line to another
  without a visible break.

- Run Boom's exits that work by a shot (197 and 198).

- Let Boom's conveyors (214 to 218 and 245 to 254) carry the player, voodoo dolls, monsters,
  corpses, items and decorations, at a constant speed or controlled by the moves of another sector.

- Draw everything Boom's lines scroll (85, 214 to 218, 245 to 251 and 253 to 255): walls in any
  direction, floors and ceilings, smoothly between tics.

- Make floors icy or muddy by Boom's line 223: the player, monsters and everything that slides move
  on them as in MBF, and bounce off walls on ice.

- Push the player by Boom's wind and currents (224 and 225), and everything alive by its points that
  push or pull (226 with things 5001 and 5002).

- Light floors and ceilings by another sector with Boom's lines 213 and 261, and what stands there
  by both.

- Draw glass, force fields and other lines that Boom's line 260 makes translucent so, in the right
  order and with monsters and items behind them.

- Draw the skies that MBF's lines 271 and 272 give single sectors, with their offsets, scrolling and
  animation, in every sky mode.

- Draw the deep water of Boom's line 242 from above and below its surface, and other illusions made
  with it, such as platforms that seem to float. It hides what is under it from monsters, and
  carries, slows and pushes bodies up to its surface. The view takes the colormaps that the line
  names, such as red under lava, or a green `WATERMAP` of Redlink's own.

- Play monsters, shots and god mode by Boom's rules on Boom maps: no ghosts of crushed corpses, no
  limit of lost souls but none through walls, no monsters stuck in door tracks, no walls that
  swallow shots below a sky, and a god mode without limits.

- Move floors, ceilings and lights by the rules that Boom changed on Boom maps: a sector is no
  neighbor of itself, each gets the brightest light around it, fast stairs crush, and blazing doors
  shut without a second sound.

- Let light switches with tag 0 change every sector without a tag under Boom rules, too, as Boom
  does.

- Build stairs by Boom's rules under them: busy sectors add no step, and every tagged sector starts
  its own stairs.

- Light the sectors that a Boom door's line tags as the door opens, and dim them as it closes.

- Bob the view under Boom rules only as the player walks, not as something pushes or carries them,
  as MBF does.

- Let hits push living monsters over ledges under Boom rules, as Boom does.

- Let corpses and items slide through solid bodies under Boom rules, so nothing on a conveyor gets
  stuck behind a monster or the player.

- Leave a voodoo doll at each earlier start of the player, as the original does. Dolls move, cross
  lines and teleport as the player would, which many Boom maps use as timers. The player takes
  the damage done to them and gets the items they touch.

- List the line specials of one or all maps with `redlink dev specials`, and the lines with a given
  number, the sectors they act on and a spot to stand on there with `--special N`.

- Move `redlink dev probe` to a program of its own, `redlink-probe`, which the game no longer
  contains. Run it with `cargo run --release -p redlink-devtools`. A new field in an engine struct
  no longer changes its digests.

- Check exactly what is staged with `cargo xtask check --staged`, or an existing commit with
  `cargo xtask check --commit REV`, whatever else the working tree holds. The check now runs its
  tests and its lints at the same time.

- Compare how a commit and what is staged play with `cargo xtask compare-play BASE`, which builds
  and runs `redlink-probe` for both.

## v0.11.0

Released on 2026-12-25.

Quicksave with F6 and quickload with F9. Redlink now chooses gameplay rules for each
add-on WAD automatically. Boom support remains partial.

### Breaking changes

- Replace `ResourceStore::decode_texture_definitions` with `decode_animated_definitions` and
  `decode_switch_pairs`, which returns the switch texture pairs whose textures exist.
- Pass those switch texture pairs to `RuntimeLevel::start` and `RuntimeLevel::from_map_data`.
- Pass the compatibility profile to `RuntimeLevel::start`, and the level from `LoadedMap` to
  `RuntimeLevel::start_profile`.
- Remove `PlayerSpawnError::InsufficientClearance`: a start without room no longer fails.
- Rename `ActorClass::cues_at_full_volume` to `sounds_at_full_volume`.
- Make engine internals private: `Activation::by_use`, `ActorState::enter`, `is_entry` and
  `following`, `RuntimeLevel::has_switch_texture`, `RuntimeSector::new` and
  `SectorMovers::take_exit_request`. `TicOutcome::exit_request` reports the exit.

### Features

- Choose Doom 1.9 or Boom rules for each add-on WAD automatically, from its `COMPLVL` lump or the
  specials its maps use. Boom support is still partial: generalized doors open when used, and
  `ANIMATED` and `SWITCHES` lumps apply, but most other Boom line actions do nothing yet.

- Quicksave with F6 and quickload with F9. F6 keeps five quicksaves and then replaces the oldest,
  which `redlink_quicksave_slots` changes, and F9 loads the newest. A save made on a different
  version of the map lists its WADs and asks before it loads. Both keys ask first unless Options >
  General Settings > Confirm Quicksave is off. `--save-dir` names another folder, and
  `--load-game` starts from a file.

- Use doors and switches with a double click of the mouse button bound to forward or strafe, as in
  the original. Options > Mouse Controls > Double Click to Use turns it on.

- Use on a double click of the mouse button held in `PlayerCommand::mouse_forward_held` or
  `mouse_strafe_held`, as the original does.

- Show tall skies from add-on WADs with their skyline on the horizon and the rest above it, as
  Helion does, with Options > Display Options > Dynamic Sky, or `Renderer::set_dynamic_sky` in the
  library.

- See more of what the game does with `--verbose`: the mounted WADs, the recognized game, and each
  level start with its rules and size. Given twice, it also lists changed settings and the numbers
  in a map that have no effect.

- Tell WADs and maps apart with `ResourceStore::mounted_wads`, which lists each file name and MD5
  checksum, and `DecodedMap::checksum`, which stays the same when a map's nodes are built again.

- Save a running `World` with `World::save` and go on from it with `World::restore`, in the library.
  `SavedWorld` is written and read with Serde and names definitions such as actor classes, so
  `LumpName`, `ActorClass`, `StateLabel` and `WeaponType` are too.

- Find an example for every operation of the definitions, resources, engine, render and scene
  libraries in their API documentation, and the errors of every one that can fail.

### Architecture

- Order the engine's modules so that each uses only the ones before it: line and sector meanings,
  the level's state, actor rules, the player, sector movers, the world. Actor rules no longer live
  inside the level. The public names are unchanged.
- Draw both HUDs and every menu page in `redlink-ui`, from plain values the app passes each frame.
- Split the audio mixer and callback, and the weapon, state and action definitions, into their own
  modules, and state the purpose of each module.

### Fixed bugs

- Stop lines without a switch texture from clicking when used or shot, such as the shot door on
  E1M2.
- Load maps that name undefined wall textures, such as `hg.wad` MAP05. Those walls count as having
  no texture, and the log names each one.
- Load maps whose translucent lines name a table of mixed colors, such as `cchest4.wad` MAP05, MAP11
  and MAP12. It was taken for a picture.
- Start maps whose player start is too low or too narrow for the player, such as `hg.wad` MAP06.
  The player can be stuck there, as in the original, until something moves or `IDCLIP` is on.

## v0.10.0

Released on 2026-12-21.

Sound arrives: sound effects and OPL music from mounted WADs play in native builds, placed
and prioritized as in classic Doom.

### Features

- Play sound effects and music from mounted WADs in native builds: weapon, pickup, monster,
  player, switch, sector mover, menu, intermission and Doom II cast sounds, and MUS and MIDI
  music through OPL synthesis from the WAD's `GENMIDI` bank during gameplay, menus and finales,
  with working `IDMUS` selection.

- Adjust persistent master, music, and sound effects volumes from Options or with F4, and turn
  audio off at launch with `--no-sound`, `--no-sfx` and `--no-music`.

- Add a compatibility switch that stops a removed actor's sound at once, as classic Doom does.

- Mix sound effects and render OPL music, offline or to a native output device, with the new
  `redlink-audio` crate: positional stereo gains, gain and pitch controls, sound origins,
  priority-based channel replacement, MUS and MIDI scheduling at the output rate, and a looping
  `MusicPlayer` with release tails.

- Decode DMX digital sound effects from mounted WADs with `ResourceStore::decode_dmx_sound`.
- Decode MUS score headers and typed events from mounted WADs with `ResourceStore::decode_mus_score`.
- Decode Standard MIDI tracks and events from mounted WADs with `ResourceStore::decode_midi_score`.
- Decode `GENMIDI` OPL instrument banks from mounted WADs with `ResourceStore::decode_genmidi`.
- Pass a camera pose and level tic count to `Renderer::set_camera_pose`.
- Propagate `PlayerSpawnError` through standard Rust errors with `?`.
- Parse a `LumpName` with Rust's `str::parse` and borrow its normalized name
  through `AsRef<str>`.

### Fixed bugs

- Install the ALSA development files on the Linux CI runners, so the version tag build of the
  Linux package succeeds.

- Play the title music and the bunny scroll music once instead of looping, start the title
  music over each time the title picture returns, and fire a pistol as "THE END" spells out.

- Start the music at once instead of five seconds late when the audio device reports a
  transient error just after it opens.

- Play the classic menu cues: the switch on backspace, message dismissal, and the detail and
  message keys; the stone step on sliders; and the oof on F7 outside a game. Quitting plays one
  of the mission's quit sounds and waits three seconds before closing.

- Let sounds follow moving monsters and the player's movement, and stop them beyond hearing range.

- Keep menu and player sounds when every channel is busy, giving way first with lift and
  moving-floor sounds, then monster and world sounds.

- Pick the classic random sight and death cues for gunners and imps, play the Spider Mastermind and
  Cyberdemon cues at full volume, and play the spawn cube and shot cues at their classic triggers.

- Play a grunt when the player lands hard after a fall.

- Let floor, ceiling, door and lift cues replace their sector's previous cue instead of stacking,
  and let item, weapon and power pickup cues overlap, as in classic Doom.

- Play Arch-vile windup, fire crackle, and blast sounds at their action triggers.

- Play Revenant swing, melee hit, and tracer launch sounds at their classic triggers.

- Play the player pain and death cues for floor and crusher damage, delay the death cue to
  the death animation, and add the Doom II overkill scream, the gib splat and the last
  chaingun shot sound on an empty refire.

- Play the blazing door's closing sound again as it shuts, the normal door sound when a
  blocked blazing door reopens, and no sound for a tagged door that is already open.

- Play the player grunt when a locked door rejects Use.

- Play heavy monster footsteps on their walk states.

- Play classic monster attack sounds: the demon lunge, melee-only claws, chaingunner, SS and Spider
  Mastermind shots, the lost soul charge, the Mancubus windup, Arch-vile raises and barrel explosions.

- Replay door motion sounds when an active door restarts or a monster reopens it.

- Play teleport sounds at the fog positions, including on monster respawn.

- Play the classic no-way sound when Use hits a closed ordinary line.

- Ignore screen wipe updates that exceed the GPU column texture limit.

- Keep turn speed stable if a Rust caller supplies an indefinitely held turn key.

- Compare and resolve WAD lump names consistently when a zero byte terminates the name.

### Architecture

- Check public documentation, rustdoc links and `Debug` implementations in
  definitions, resources, engine, render and scene during `cargo xtask check`.

### Breaking changes

- Handle `ResourceError::AudioDecode` in exhaustive matches on `ResourceError`.

- Match `ResourceError::Read` for WAD file read failures. `ResourceError::Parse`
  keeps the parser failure as a standard error source.

- Use `World::teleport_player` to reposition the player in diagnostics.
  `World::parts_mut` is internal to engine tests.

- Use `World` for direct linedef activation in diagnostics. The corresponding
  `SectorMovers` methods are internal.

- Use `SimulationRate::DEFAULT` for the classic 35 Hz simulation rate.
  Custom rates are available only in engine tests.

- Use `World::tick_without_player_movement` for stationary-player diagnostics.
  `SectorMovers::tic` is internal.

- Advance gameplay with `World::advance` or `World::tick`. The standalone
  elapsed-time methods on `PlayerBody` and `SectorMovers` have been removed.

- Pass one `CameraPose` as `ThingFrame::camera` in place of separate
  `camera_position` and `camera_forward` arrays.
- Use `PositionQueryResult::contacted_lines()` for a borrowed slice of line
  indices. The candidate buffer and iterator are internal. Use `fits()` and
  `blocking_line` to check clearance instead of matching `PositionBlockReason`.
- Use `ResourceStore::load_map_with_status` for progress callbacks. The simpler
  `load_map` takes just the marker and palette. Use `mount_iwad` for a base game
  without add-ons.

### Known limitations

- The browser build has no audio output.
- Item respawn sounds, multiplayer chat sounds and the classic map 8 hearing-range exception
  are not played yet.

## v0.9.0

Released on 2026-12-18.

A major internal refactor separates world simulation, resource loading and scene
preparation while expanding controls, display options and developer diagnostics.

### Features

- Add a compatibility switch for the classic Lost Soul limit.
- Show the current level's 35 Hz world tic count in Dev Settings.

- Draw map things and actors in `redlink dev snapshot` and compare captured
  views against reference PNGs with `--against`.

- Run a map's player, sector movers, and actors without a window with
  `redlink dev world-sim`.

- Choose a preset window resolution in Display Options; maximize or restore
  from the title bar while keeping the taskbar visible.
- Keep Doom II-only monsters and things out of Doom games.
- Add Lookstrafe under Options > Mouse Controls to strafe with horizontal mouse
  motion.
- Hold either Alt key and move the mouse sideways to strafe.
- Close the automap when the player dies. Tab can open it again.
- Show repeated messages in one row with a count such as `(x2)`. Each repeat
  moves the message to the newest row and restarts its four-second timer.
- Add up to four keys or mouse buttons to player actions under Options >
  Keybindings; the oldest is replaced when a fifth is added. Save bindings in
  `redlink.cfg`.
- Attack with the left mouse button. The click that captures the mouse does not
  fire.
- Add Mouselook under Options > Mouse Controls. When it is off, the view stays
  level and the mouse only turns it.
- Add Invert Mouse under Options > Mouse Controls. It swaps looking up and down.
- Add Stretch Sky under Options > Display Options. It makes the sky as tall as
  the view, so rooms with a sky floor show it down to the bottom. It is off by
  default.
- Give the Options categories fuller names, and split Video into Display
  Options, for how the view looks, and Video Settings, for gamma and vertical
  sync.
- Fill Options > Accessibility. Set how much the view and the weapon bob and how
  strong the red and gold tints are. Draw flickering rooms in a steady light,
  turn off the light or the picture of the muzzle flash, and brighten dark
  rooms. Keep normal colors during invulnerability, or shift colors that are
  hard to tell apart with protanopia, deuteranopia or tritanopia.
- Fill Options > Dev Settings in builds with developer tools: fly the camera
  freely, freeze the world, show the position, show the graphics backend and
  draw calls, hide the weapon and quit with a second Escape.
- Add `redlink dev probe`, which plays scripted games, special lines, pickups
  and position checks on every WAD in a folder and writes digests of how the
  engine plays. With `--against` it compares two runs, so a change that must
  not change play can be checked.

### Architecture

- Reorganize the engine around a tic-driven `World` that owns the running
  level, player and sector movers. Map exits, intermission, finale and restart
  flow now run in the engine and can be tested without a window. Use
  `World::tick` in place of the former public `step_player`.
  `PlayerStepOutcome` is now `TicOutcome`.
- Separate runtime levels from resource loading. Map records and lump names
  live in `redlink-definitions`; load maps with `ResourceStore::load_map` and
  start them with `RuntimeLevel::start`. The runtime no longer retains the
  decoded map. `RuntimeLevel::load`, `LoadedLevel`, `LevelLoadError` and
  `RuntimeLevel::source_map` have been removed.
- Share map mesh, artwork and sprite preparation between the app and developer
  tools through `redlink-scene`. Share picture placement and text wrapping
  through `redlink-ui`.
- Split the app, renderer, resources and engine into smaller, focused modules.
  Consolidate repeated GPU setup, map lookups, special tables and actor setup.
  Kept original behavior is marked with `QUIRK:` comments, and lint exceptions
  require a reason.

### Fixed bugs

- Make `compat_hitscan_thing_diagonal` apply the classic diagonal intercept
  to autoaim and bullets.
- Check the real player body when monster missiles collide at spawn.

- Apply resolution presets to the open window and move an existing player
  binding when its key or mouse button is assigned to another action.

- Clip world-sprite texels at their sector's floor, including while it moves.
- Play no longer depends on the frame rate. When one frame covers several
  tics, the player and the world take turns on every tic, as in the original,
  instead of the player making all its moves first. A use now waits for the
  next tic.
- Leave blue armor on the floor when the player already has 200 armor points,
  also when they came from armor bonuses, as in the original and Helion. It
  used to be picked up and raise the armor class.
- Let raising a ceiling to the highest neighbouring ceiling find neighbours
  across lines without the two-sided flag, as every other search for
  neighbouring sectors already does and as in Helion.
- Take the key cards and skulls away when the player leaves a level. They used
  to open locked doors on the next map.
- Start the next level with a fresh player after leaving one dead, as when the
  body slides over an exit line. The player used to arrive dead.
- Ignore keys held or pressed on the intermission when the next level starts.
  They used to fire or change the weapon there.
- Keep the weapon in hand when the player leaves during a weapon change.
- List episode four in the menu only when the IWAD or an add-on has it. Doom
  shareware used to offer it.
- Run crushers as in the original: normal-speed ones slow down while they
  squeeze somebody, and a stopped one starts again from its line. Line special
  25 works by walking over it, not as a switch, and 72 no longer hurts. Floor
  crushers stop 8 units below the ceiling, and crushers draw blood.
- Crush monsters, corpses and players that stand only partly under a crusher.
  Dropped items and corpses at the edge of a closing door are crushed too.
- Stop doors and lifts for monsters that stand only partly in their way, and
  carry monsters, corpses and items at the edge of a moving floor along. They
  used to hang in the air or sink into the lift. A closing door pushes a
  floating monster down before it opens again.
- Place the MegaSphere only in Doom II's games. Maps for Doom could hand it out
  too.
- Let a radiation suit leak by chance on the most damaging floors, 5 times in
  256, as in the original. It used to leak after a fixed number of hits.
- Draw flickering lights and the first direction of perpetual lifts from the
  level's random numbers, so they vary with what happens there, as in the
  original. They used to follow the same fixed sequence on every map.

## v0.8.0

Released on 2026-12-12.

Redlink now starts at the title screen and includes intermissions and finales,
a reorganized Options menu with persistent settings, and headless rendering
tools. This milestone also improves map rendering, combat and large-map
performance.

### Features

- Cycle the title pages and press any key to open the menu. End a game from
  Options or with F7 and return to the title screen after confirmation.
- Count up kills, items, secrets and time at intermission, with Doom and Doom II
  par times. Doom's episode maps animate, mark completed levels and point to
  the next one.
- Show the finale story text, Doom's end picture or bunny scroll, and Doom II's
  cast call. Attack or Use advances the cast by killing the current monster.
  Title, intermission and finale art retain their proportions on wide screens,
  and finale story flats fill the screen.
- Browse scrolling Options categories with a gold selection and a DOORTRAK
  scrollbar. Mouse settings have their own page. Keybindings, Controller and
  Audio are marked Coming Soon.
- Set horizontal field of view at 4:3 under Options > Video, with Hor+ on wide
  screens. Set gamma there or with F11, and turn vertical sync off if desired.
- Toggle the frame-rate display under Options > HUD or in the F12 debug menu.
  The display omits the debug label and moves up when the noclip indicator is
  absent.
- Toggle the automap's title and its time, monster, item and secret counts under
  Options > Map. The title sits above the mini HUD.
- Save a player name under Options > Player Settings for future gameplay use.
- Save settings and compatibility flags in `redlink.cfg` in the platform's
  configuration directory or in the file supplied with `--config`. See
  the settings and defaults in the [example configuration](docs/redlink.cfg.example).
- Change compatibility settings under Options > Compatibility. Each switch has
  a description. Blocklink Misses restores the original movement check's misses
  against some wide monsters and defaults to off. Hall of Mirrors retains
  earlier pixels where the map draws nothing and defaults to on. The debug menu
  shows compatibility switches in a centred column that wraps on narrow
  screens.
- Enable fast monsters with `--fast` and monster respawning with `--respawn` at
  any skill.
- Render a headless PNG with `redlink dev snapshot OUT.png`, using a software
  adapter as a fallback. Pass a position with `--at` and run tics or trigger lines
  before rendering with `--tics`, `--cross` and `--use`. The free-flight position
  display can be pasted into `--at`.
- Sample one or all maps for uncovered pixels with `redlink dev view-coverage`
  and pass any reported camera position to `redlink dev snapshot --at`.
- Start `redlink dev actor-sim` at coordinates from `IDMYPOS` or free flight with
  `--at`. Both `actor-sim` and `frame-stats` can hold fire with `--fire`, keep
  player one alive with `--god` and report missiles in flight. Frame statistics
  also report CPU time for simulation and sprite preparation.

### Fixed bugs

- Keep monsters, sectors, lights and animations running with
  `--dev-free-flight`, which froze the world for the whole session. The new
  `--dev-freeze` switch does that on its own.
- Explode plasma, rockets and fireballs where they hit a lower wall. They
  climbed steps of up to 24 units and exploded on the upper edge, as in the
  original; Helion stops them too.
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
- Keep the player's body and view above the floor under a crusher and carry
  the dead player, corpses and items up with rising lifts and floors. Keep
  flying monsters and exploding missiles above the floor under descending
  ceilings.
- Load maps with very many SEGs in seconds where loading could take minutes.
  Maps with many pillars in a single BSP leaf can now finish loading.
- Draw monsters, items and decorations with the palette's own colours, not
  brightened a second time. They looked washed out beside the walls, most of
  all under the pain, pickup and suit tints or with gamma correction.
- Return to the menu with its pictures intact when a new game's map fails to
  load, instead of stopping with a screen sprite error.
- Ignore stray bytes after the last complete PLAYPAL or COLORMAP table, as
  the original does.
- Centre a status bar wider than 320 columns, such as a widescreen STBAR,
  so its fields line up with the numbers, arms and face drawn over it.
- Tile the border flat beside the status bar and around a reduced view at
  the page's scale, as every other tiled flat is, instead of one texel per
  screen pixel. Its tiles, and the loading screen's, start at the page corner.
- Draw a masked middle texture down to its side's own floor, and up to its
  own ceiling, when that side draws no lower or upper wall, and past them
  where the eye is beyond them, as the original does.
- Draw floors, ceilings and skies on both sides of pillar corners and out to
  the walls. Close gaps, missing wedges and flickering pinholes along the
  joins.
- Draw the parts of a BSP leaf that none of its walls faces, or that a wall
  cuts off, with the sector around them, found from the linedefs. Strips of
  floor no longer go missing or float at another sector's height.
- Change the flat of a whole floor when a BSP leaf draws it in several parts.
- Stop drawing floors and ceilings outside the map. Without clipping, stray
  ones floated in the rock around the rooms.
- Carry the floor or ceiling on past steps without a texture, as the original
  does. A free-standing invisible barrier no longer covers what lies behind it
  with its own floor.
- Continue a room's ceiling across an opening to a higher ceiling or sky that
  the original never shows, when the steps are untextured and rise too far.
- Keep the floor of a pit with untextured walls from spreading under the room
  around it.
- Draw the floor and ceiling of the room around a force field's free-standing
  lines where the field's own planes are out of sight or have moved away, as
  the original shows them.
- Draw overlapping masked middle textures in the original's order to keep them
  from flickering through each other or hiding switches.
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
- Pick up items within reach across sector boundaries or when walls refuse the
  move, including keys tucked in a niche behind a high step.
- Draw the loading screen of a game started from a level with the plain
  palette, not the pain or pickup tint the level had.
- Stop the player at passages exactly as wide as its body, as the original
  does in practice; hugging a wall let it squeeze in.
- Move the mini HUD (screen size 11) to the bottom-left corner, where game
  messages no longer cover it.
- Tint the sky's edge caps with the pain, pickup and suit palettes, gamma and
  the fixed colormaps, as the rest of the sky, so looking up keeps the tint.
- Draw the walls of sectors that start closed and open only after a boss dies.
- Stop shots at the floor or ceiling they are aimed into, with the puff
  there, instead of at the foot of the next wall; the
  `shots_pass_through_planes` compatibility flag, in the debug menu,
  restores the original's behaviour.
- Keep bullet puffs at the point where a shot strikes or grazes a step's lower
  or upper texture.
- Keep the border flat beside the status bar on wide screens while the
  automap is open.
- Show the monsters the boss cube brings that the map never places, and
  their missiles, which were invisible but still solid.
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
- Show the loading screen immediately at startup and when starting a new game,
  and melt directly from it into the new game. Use the running game's own art,
  including Doom's imp fireball, and keep the face and skulls visible with tall
  logos.
- Draw the level once more after its exit is taken, so the exit switch shows
  flipped and the intermission melts in from it, as in the original.
- Let the dead player's body slide on off a step as monster corpses do, as in
  the original, behind the `corpses_slide_off_steps` compatibility flag.
- Ignore walls that a slide trace never crosses. With
  `slide_traces_whole_lines` enabled, short traces can still meet walls
  beyond their ends, as in the original.
- Align the automap grid to the map's `BLOCKMAP` origin, as the original does,
  instead of guessing it from the map's bounds.
- Fire shots and missiles where the player looks when autoaim finds no
  target, as Helion does with free look, instead of always level.
- Restore Doom II's conditional monster telefrags. Where the original allows
  them, monsters spawned by boss cubes and teleporting monsters kill anything
  at their destination, including the player. The compatibility switch can
  disable this behavior.
- Select and click menu rows wherever the mouse is across the screen, not only
  over their labels.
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

### Performance

- Use actor blocklinks for movement checks, hitscans and dropped-item pickups.
  Restrict traces to the blockmap cells they cross and stop sight checks at the
  first blocking line.
- Cull scene clusters by frustum on the GPU where the device supports indirect
  draws, and fall back to CPU culling. Skip things outside the view in groups
  before preparing their sprites. Pack world sprites into an atlas as wide
  as the GPU allows.
- Find nearby lines, step actors and walk a shot's blockmap blocks without
  allocating. The warmed-up world tic regression test allows at most four
  allocations, down from 29.

### Architecture

- Expose the checked Doom-to-renderer camera conversion as `CameraPose::from_map`
  for the app, developer snapshots, and library users.
- Mount the launch WADs and find the palettes, colormaps and texture
  definitions in `redlink-resources` rather than the app, so tools outside the
  app load a game the same way. The engine loads a level from them
  (`RuntimeLevel::load`) and reports which walls scroll.
- Turn decoded resources and the CPU scene into the renderer's upload format
  in `redlink-render` (`SceneAssets`, `Renderer::upload_map_scene`), not the
  app.
- Support headless rendering with a software adapter fallback and read
  screenshots from any renderer.
- Add `redlink-samples` with a short example that loads a map through the
  public resource API and an example that renders a player start view to a PPM.
  Workspace checks compile the examples without running them.
- Gather the developer tools in a new `redlink-devtools` crate: the IWAD, GPU,
  map geometry and actor simulation reports and the frame statistics. It uses
  only the libraries, and `cargo xtask check` fails if it depends on the app,
  winit, `redlink-input` or `redlink-ui`. `--inspect-map-geometry` now prints
  its report on standard output.
- Test world-tic determinism by running the same world twice and reporting the
  first field that differs. Add property tests for WAD mounting and picture,
  flat and map decoding.

### Breaking changes

- `--noclip` is now `--dev-free-flight`, since noclip names the `IDCLIP`
  cheat.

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
