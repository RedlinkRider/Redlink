# Changelog

## Unreleased

## v0.13.0

Released on 2027-01-01.

Mods can now change how monsters fight, build new weapons and tell their own stories from the
title screen to the cast call. Redlink reads DeHackEd patches and UMAPINFO 3.0, and adds partial
support for MBF, MBF21 and ID24.

**Redlink now uses GPL-3.0-or-later.** Previously it used GPL-3.0-only.

### Breaking changes

- Saved games use format 3. Redlink can no longer load saves from v0.12.0.
- Remove `--record`, `--play-demo`, `-record` and `-playdemo`. They only logged warnings.
  Historical demo playback is no longer planned.
- In `redlink-engine`, pass the map's `GameDefinitions` to `RuntimeLevel::start` and
  `RuntimeLevel::from_map_data`. Use those definitions in place of `doom_monster_definition`
  and `doom_thing_appearance`. Both `doom_pickup_kind` and `GameMessage::text` now need the definitions too.
- `translucent_lines` now maps line indices to optional front sidedef indices.
  In `redlink-scene`, `texture_scrolls` writes `TextureShift` values and `ThingFrame` requires
  `sector_colormaps`.
- In `redlink-render`, `SceneMaterial`, `WorldSpriteImage` and `ScreenImage` gain `colors` and
  `drawn_size`. `MaterialTexels` gains `colors`. `SceneAssets` gains `high_resolution`,
  `translucency` and `skies`.
- `SceneMaterial::translucency` replaces `opacity` with separate foreground and background
  weights. `SkyProjection` is now a struct with a `source` field. `WorldSprite` gains `colormap`
  and `translucency`.
- `ScreenSprite::part` selects a region of an image. `ScreenShade` gains `PlainTranslucent`.

### Features

#### Patches and gameplay

- Load DeHackEd patches from `DEHACKED` lumps or with `--deh FILE` (`-deh`). Change things,
  states, weapons, ammunition, cheats and text, or rename sprites, sounds and music.
  Classic `Sound` and `Sprite` blocks have no effect.
- Use Boom's named flags, action functions, strings and par times. Patch files can include
  other files. DEHEXTRA and DSDHacked let patches add things, states, sprites and sounds.
- Choose rules through `COMPLVL`, `GAMECONF` and `OPTIONS`. Patches can also request MBF21
  or ID24. Redlink logs patch features excluded by an explicit compatibility level.
- MBF adds friendly monsters, bouncing objects, touch-sensitive mines and dogs that need
  WAD artwork. Monsters can help allies, avoid crushers and stay on lifts. Barrels, corpses
  and dropped items can tip over ledges.
- MBF21 patches can define attacks, homing and piercing missiles, conditional jumps,
  item drops and weapon ammunition costs. Maps can block players and monsters separately,
  scroll walls and kill instantly on contact with a floor.
- ID24 adds monsters, decorations, ambient sounds and two weapons. Select the incinerator
  with 8 and the calamity blade with 9, or rebind them. Their artwork and sounds come
  from `id24res.wad` or Freedoom's `fd24res.wad`.
- ID24 patches can add weapons and ammunition, set starting equipment, weapon priorities,
  pickup rewards, respawn rules and self-damage. The limits are 64 weapons and
  32 ammunition types, including the built-in ones.

#### Maps and campaigns

- `GAMECONF` can override `--iwad` and load required WADs, including ID24 resources.
  Redlink searches beside the mod and the supplied IWAD.
- `UMAPINFO` defines episodes, map titles, authors, exits, skies, music, par times and boss
  actions. Maps can disable free aim. Long stories shrink or scroll as they appear.
- WADs can supply animated intermissions with music, custom endings, palettes and cast calls.
  `DEMOLOOP` cycles through title pictures and skips demos.
- ID24 line specials shift and rotate flats, scroll both sides of walls, color sectors,
  clear inventory on exit and change music. Saves remember the song, including selections
  made with `IDMUS`.

#### Graphics and controls

- Use flats on walls and wall textures on floors and ceilings. Maps can open with missing
  flats. `SKYDEFS` supports scrolling, layered and fire skies.
- PNGs retain true colors under lighting and screen effects. WADs can recolor sprites and
  supply translucency tables for walls, things and weapon frames. Redlink approximates the
  tables, so individual colors can differ.
- `SBARDEF` lets WADs replace status bars and HUDs with layouts for different view sizes,
  including minimaps and weapon carousels. Under Options > HUD, enable speed and input
  displays on bars that provide them.
- Find screen effects under Display and fixed shortcuts in Keybindings. Enable Toggle Fists
  and Chainsaw under Gameplay to switch back to fists with 1 without berserk. It defaults to off.
- Native loading screens show progress. Startup and new games skip them when ready within
  150 ms.

#### Builds and tools

- Version tag builds now target Intel and Apple silicon Macs separately. Native macOS
  builds and Metal frame presentation still need verification.
- Audit missing surfaces across mounted maps with `redlink dev map-geometry --audit`.
  Check a commit's size and subject with `cargo xtask commit-size`.

### Architecture

- Each level shares numbered definitions of things, states and weapons across gameplay,
  rendering and the cast call.

### Fixed bugs

#### Play and progression

- Voodoo dolls keep gliding over floors at −32768 and pushing against obstacles until they
  move. This restores the timing of KDiKDiZD's first door.
- A body can trigger a line that ends just short of its center's path. This releases the
  cacodemon needed to progress on Eviternity II MAP01.
- MBF21's `NoiseAlert` wakes monsters near the actor raising the alarm. This restores
  several traps on Eviternity II MAP02.
- Monsters above Boom deep water can see players lower down outside it. The boss on
  Eviternity II MAP30 now wakes up.
- Flying monsters can no longer sink into the player while infinitely tall things are enabled.
- Bullets pass through gaps in fences and bridges whose lines refer to a sector at a
  different height.
- Decorations turned into monsters by patches respect ambush and friendly flags and wait
  before their first attack.
- Missiles given gravity by a patch now fall in flight.
- Holding the chainsaw prevents knockback even from rockets fired before switching weapons.
- Dead cacodemons, pain elementals and Commander Keen fall immediately. Dead lost souls
  placed by a map disappear after a few tics.
- Hits and explosions barely move Commander Keen and the boss brain now that both have
  their original mass.
- Players can pick up health and armor bonuses and soul spheres even at 200%.
- `--no-monsters` removes only lost souls and things that count toward kills.
- A frame spanning multiple tics stops at the tic that triggers a level exit.

#### Maps and rendering

- REKKR E1M5, E3M5 and E3M6 load despite zero-length BSP partitions. Across such partitions,
  rooms no longer duplicate neighboring floors and ceilings, and overlapping masked and
  translucent walls draw in the correct order.
- Thin subsectors spanning several rooms use the surrounding sectors for stray pieces.
  This closes a hole beside the switch alcove on Eternal Doom MAP28.
- Close gaps where map nodes place a strip of floor or ceiling behind a wall, as on Doom II
  MAP28 and MAP29, or leave it open beyond the map boundary.
- Wide barriers with missing step textures reveal the floor or ceiling behind them.
  Where different flats meet, the view determines which appears.
- Lines without the two-sided flag draw as solid walls even with two sidedefs.
  Their middle textures now cover the full height.
- Eviternity II maps use the sky named in `UMAPINFO`. Gaps in sky transfers no longer
  show mirrored patches of the same sky.
- High-resolution replacements between `HI_START` and `HI_END` retain the original display
  size. Voodoo Guns menus, weapons and walls were oversized.
- Apply PNG sprite offsets from `grAb` chunks and decode pictures whose columns share
  post data. Those pictures could show a checkerboard.
- Show items and decorations with different sprites for each direction, as in KDiKDiZD.
  Doom II's missing pool of brains (thing 81) also appears.
- The sprite atlas can grow to the GPU limit, allowing Eviternity II MAP30 to load.
  If sprites still exceed that limit, the current session stays open.

#### Menus, sound and performance

- Correct the swapped cells and rockets in the status bar and move the ARMS numbers one
  pixel right.
- Show full-screen level titles on the “Entering” screen and restore Doom's spacing below
  “Entering” and above “Finished!”.
- Ignore mouse clicks during the quit sound so they cannot reopen the menu.
- Restore the hero's death sound in Doom II's cast call and keep distant sounds audible
  on map 8.
- Raise OPL pitch by one octave to match DMX and correct attenuation for carriers and
  additive modulators.
- Avoid rebuilding the palette lookup table for each PNG. This saved about 15 ms per
  small picture in the measured case.
- Check what each body stands on once per tic for conveyors. Over a thousand carrying
  floors had slowed Eviternity II MAP01 to a crawl.
- Simplify the classic sky fade shader and use CPU culling on Intel Tiger Lake GT1 with
  Vulkan, where GPU culling measured slower.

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
- Things that a patch marks `TRANSLUCENT` show what is behind them, as in Eviternity II and Dominus
  Diabolicus. If the WAD brings a `TRANMAP`, they mix as it says and may glow.
  Frames can name a table of their own with ID24's `Tranmap`.
- Translucent lines mix with what lies behind them as the table they name says, as in `cchest4.wad`,
  or as the WAD's `TRANMAP` does.
- Floors and ceilings can show skies of their own, which ID24's `SKYDEFS` lump gives to other flats
  than `F_SKY1`. Shots vanish in them, too.
- The `SKYDEFS` lump can place, stretch and scroll any sky, put a second one in
  front of it, and set it on fire as in the PlayStation version of Doom.
- Maps can end with a WAD's own cast call, picture or bunny's page, which ID24's `endfinale` names in
  `UMAPINFO`, as after `MAP30` of Dominus Diabolicus.
- The pages between maps can have backgrounds with animations and songs of a WAD's own, which ID24's `exitanim`
  and `enteranim` name in `UMAPINFO`. They can depend on the maps finished before, which saved games now keep.
- The title screen shows the pages that a WAD lists in ID24's `DEMOLOOP`, with their songs and melts.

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

## Older versions

See the [changelog history](docs/versioning/changelog-history.md) for v0.11.0 and earlier.
