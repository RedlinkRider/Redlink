# Changelog

## Unreleased

**New license: GNU General Public License v3.0 or any later version (`GPL-3.0-or-later`).** It was
version 3 only (`GPL-3.0-only`) before.

### Breaking changes

- Raise the format of saved games to 3: Redlink refuses saves made with v0.12.0.
- Remove `--record` and `--play-demo` (`-record` and `-playdemo`), which only logged a warning.
  Playing back historical demos is no longer planned.
- `SceneMaterial`, `MaterialTexels`, `WorldSpriteImage` and `ScreenImage` of `redlink-render` have a
  field `colors`, for true colors, and all but `MaterialTexels` have `drawn_size`, for pictures of more
  detail. `SceneAssets` has `high_resolution`, the pictures of that kind.
- `ScreenSprite` of `redlink-render` has a field `part`, to show only a part of an image, and `ScreenShade`
  has `PlainTranslucent`, to let through what lies behind.
- `SceneMaterial::translucency` of `redlink-render` replaces `opacity`: a share of the front and one
  of what lies behind. Its `sky_projection` is a structure, whose `source` is what it was before.

### Features

- Add separate macOS builds for Intel and Apple silicon to the version tag workflow.
  Native macOS builds and Metal frame presentation still need verification.
- Enable Toggle Fists and Chainsaw under Options > Gameplay to switch from the chainsaw to fists
  with slot 1 even without berserk. It defaults to off.

- Load DeHackEd patches from `DEHACKED` lumps and with `--deh FILE` (or `-deh`). They change things,
  frames, pointers, weapons, ammunition, `Misc` numbers such as starting bullets, cheat codes,
  messages, map names, stories and other texts, and rename sprites, sounds and songs. Decorations
  and items a patch brings to life act. Boom's extension counts too: names of flags, action
  functions and texts, par times, patch files that include others, and the `[SPRITES]`, `[SOUNDS]`
  and `[MUSIC]` sections of later ports. The log names what is left out.

- Native loading screens and map loading messages show the current stage. The window title stays
  `Redlink`. Native startup and new games skip the loading screen when ready within 150 ms.
- Check with `redlink dev map-geometry --audit` that no floor, ceiling or wall is missing on any map
  of the mounted WADs. It gives the reason for each gap and fails on unexplained ones.
- Check the size and subject of what is staged, or of an existing commit, with
  `cargo xtask commit-size`. It fails above the limits, but never stops Git.

- Group screen and visual effects settings under Display, identify fixed shortcuts in
  Keybindings, and clarify labels and descriptions throughout Options.

- WADs whose `COMPLVL` lump says `mbf` or `mbf21` get rules of their own instead of Boom's. Only
  monsters out of boss cubes kill what they land on, on every map, and in MBF a dead player no
  longer leaves the level by sliding over an exit. Without that lump, a patch that says
  `Doom version = 2021` asks for MBF21's rules.
- Follow the `comp_*` entries of a WAD's `OPTIONS` lump, as for ghosts, stairs or stuck monsters,
  from Boom's rules on.
- Patches can use MBF's action functions `Detonate`, `Spawn`, `Turn`, `Face`, `Scratch`,
  `PlaySound`, `RandomJump`, `Die`, `Mushroom` and `LineEffect`.
- Things that a patch gives MBF's `BOUNCES` flag bounce off floors, ceilings and walls, and those
  with `TOUCHY`, such as mines, die when something touches them.
- Monsters that a map or a patch makes friendly, as in MBF, fight for the player.
- Under the rules of Boom and later, monsters go back to an earlier enemy when they lose the current
  one. Under MBF's they look for another while they cannot see theirs. A WAD's `OPTIONS` can change
  both, forbid infighting and have monsters help each other.
- Under MBF's rules monsters keep away from crushers, stay on a lift with their target, and step
  back from ledges they hang over. Dogs jump down to a friend. A WAD's `OPTIONS` can also have
  monsters climb steep stairs and back away from the player's fist or chainsaw.
- Under MBF's rules corpses, barrels and dropped items that hang over a ledge tip over it.
- Under MBF21's rules all monsters respawn on Nightmare, charging lost souls bounce off ceilings, and
  slow conveyors carry voodoo dolls at full speed.
- Maps can hold MBF's dogs, which need pictures from a WAD.
- Patches can give things MBF21's properties: groups that do not fight, shoot or blow up each other,
  missiles that rip through bodies, low gravity, melee range, speed on Nightmare and the traits that
  only bosses, lost souls or the cyberdemon had.
- Patches can also give weapons MBF21's flags and `Ammo per shot`. Under MBF21's rules new ammunition
  changes to the best weapon it lets fire again.
- Patches can give states MBF21's arguments and use its action functions for monsters: attacks,
  missiles that seek, spawned things, jumps on a condition, changes of flags and raising corpses.
  Those for weapons work too, so a patch can build a weapon of its own.
- Under MBF21's rules lines can block walking monsters or players alone,
  lines 1024 to 1026 scroll walls, and floors can kill at once.
- Patches can add states, things, sprites and sounds, by DEHEXTRA's names or under any number, and
  things are no longer limited to 65535.
- WADs made for ID24 have its new monsters, decorations and ambient sounds. A `GAMECONF` lump asks
  for ID24, or a patch that uses it. `id24res.wad` or Freedoom's `fd24res.wad` has the pictures.
  The incinerator and the calamity blade are on keys 8 and 9, which the options can change. Patches
  can also move weapons to other keys, order them, say what the player starts with, and add weapons
  and ammunition of their own.
- Patches can say what a killed monster leaves, with `Dropped item`. Under ID24's rules they can also
  add strings of their own, whose names start with `USER_`, and say what an item gives, with which
  message and sound, whether it stays, how soon and how often a monster rises again on Nightmare,
  and how much its explosions hurt itself. For ammunition they can set what each clip, box, weapon
  and backpack gives, also when dropped, and how much more there is on each skill.
- Patches cannot use what is newer than the level a WAD names in `COMPLVL`; the log lists it.
- Follow a WAD's `UMAPINFO` lump, revision 3.0 of the specification. The log names mistakes in it
  with their lines. It gives maps their titles, in the automap, on loading screens and on the
  screens between maps, there with the author, and says which maps their exits lead to. Their music
  and par times count too, and so do their own pictures behind the screens between maps, the stories
  told after them, with their backdrop and song, how they end the game, and what the deaths of their
  bosses start. The New Game menu lists their episodes, for Doom II too. Where a map forbids to aim
  up and down (`freeaim = disallow`), the view stays level. An ending can have
  a palette of its own (`endpalette`).
- Follow a WAD's `GAMECONF` lump, from ID24: start the main game it names instead of the one given,
  and load the WADs it needs. Both are looked for beside that WAD and beside the given main game. If
  the WAD asks for ID24, `id24res.wad` or Freedoom's free `fd24res.wad` loads by itself. The lump
  also chooses the rules, as `COMPLVL` does, and their options. What ID24 adds to maps and things
  does not work yet.
- Floors and ceilings can show wall textures and walls can show flats, as ID24 allows. A map with a
  floor that no loaded WAD knows opens without it instead of ending the launch.
- ID24's lines 2048 to 2056 shift and turn the flats of floors and ceilings, also in maps for MBF21.
- ID24's lines 2075 to 2081 color sectors with the colormaps a WAD brings, and everything in them.
- ID24's lines 2057 to 2068 and 2087 to 2098 change the music while a map is played. Saved games keep
  the song, also one chosen with `IDMUS`.
- ID24's lines 2082 to 2086 scroll both sides of a wall.
- `bossaction` in UMAPINFO also takes the DeHackEd number of a thing, as ID24 allows, and the names of ID24's own
  things, such as `DEHTHING_Tyrant`.
- ID24's exits 2069 to 2074 take away what the player carries.
- Patches can give things other colors: with ID24's `Translation`, and in any WAD with the original's
  `TRANSLATION` flags. Some monsters of REKKR, NeoDoom and KDiKDiZD's second part were meant to look
  different and now do.
- PNG pictures show in their true colors: walls, floors, skies, things, weapons, menus and screens,
  also in the dark, under colored light and when hurt or invulnerable. Those with only colors of the
  palette look as before.
- Pictures between ZDoom's markers `HI_START` and `HI_END` show in place of the ordinary ones of their
  names, at their size: walls, floors, things, weapons, menus and screens. Voodoo Guns looks as meant.
- Show the status bars and HUDs that a WAD defines in an `SBARDEF` lump, from ID24, in place of Redlink's
  own. View sizes up to 10 show the first one, larger ones the next. The view ends where the bar begins.
  Messages, titles, statistics, time, position and frame rate that a bar shows leave their usual place.
  Two new settings under Options > HUD let bars that can do so show your speed and what you pressed last.
  Weapon carousels appear while you change weapons, also where the WAD has no icons for them, and
  minimaps follow you.
- Stories that do not fit the page shrink, and very long ones scroll as they are typed.

### Fixed bugs

- WADs with many PNG pictures load faster: about 15 ms less for each small picture.

- The status bar's table of ammunition had cells and rockets swapped, and the numbers of the ARMS
  panel stood one pixel too far left.

- A thin leaf the node builder leaves in a map no longer lays its floor and ceiling across the rooms
  its cell crosses. The parts of such a leaf that none of its walls face now take the sector around
  them even when the middle of the part lies in rock. Eternal Doom's MAP28 showed a grey line on a
  wall and a hole in the floor beside the switch alcove.

- Nothing the player hurts is pushed while the chainsaw is in hand, as in the original. Rockets fired
  before the change still pushed.

- Pictures between ZDoom's markers `HI_START` and `HI_END`, larger versions of others, no longer
  take their place at the wrong size. Voodoo Guns showed menus, weapons and walls far too large.
- PNG sprites are placed by the offsets they bring in a `grAb` chunk.

- Voodoo dolls glide on over a floor at -32768 and keep pushing against an object until it is gone,
  as in the original. KDiKDiZD's hidden machinery stopped without this, such as its first door.

- Maps have the sky that `UMAPINFO` names. Eviternity II showed patches of another sky in its own, and
  some of its maps the wrong sky altogether. Parts of a sky that a map left out of a sky transfer no
  longer show the same texture mirrored.

- Bodies set off the lines they touch while passing beside them, not only those their middle passes
  over, as in the original. The cacodemon that opens the way on in MAP01 of Eviternity II never came
  without this.

- Levels with very many sprites load, such as MAP30 of Eviternity II: the sprite texture can be as large
  as the graphics card allows. If a level still has too many, the game goes on instead of closing.

- Level title pictures that fill the screen show on the "Entering" screen, as Eviternity II's do. It
  stayed black, because they were drawn below its bottom edge.

- MBF21's `NoiseAlert` wakes the monsters around the thing that raises it, not those around the
  player. Several traps in MAP02 of Eviternity II stayed empty without this.

- Monsters standing above the surface of Boom's deep water see players lower down outside it. Without
  this, the boss in MAP30 of Eviternity II never woke up, so nothing could aim at it or hurt it.

- Flying monsters stop at the player whatever their height, as at one another, unless the option for
  infinitely tall things is off. They could sink into the player, where they neither attacked nor
  could be hit.

- Bullets no longer stop in the air at lines that belong to a sector of another height than the room
  around them, as some fences and bridges have.

- Decorations that a patch turns into monsters wait in ambush or are friends when the map says so,
  and have the delay before their first attack.

- Missiles that a patch gives gravity fall in flight. They flew straight.

- Maps with many carrying floors run at full speed. The first map of Eviternity II, with over a
  thousand, was too slow to play.

- Dead cacodemons and pain elementals fall to the floor at once, as in the original, and so does
  Commander Keen. They hung in the air until something touched them.

- Items and decorations with a picture for each side, as KDiKDiZD has, are drawn and turn as the
  player walks around them. They were missing.

- The dead lost soul that some maps place vanishes after a few tics, as in the original.

- Health and armor bonuses and soul spheres are taken at 200% too, as in the original.

- `--no-monsters` leaves out only lost souls and what counts as a kill, as in the original.

- Draw Doom II's pool of brains, map thing 81, which was missing.

- Hits and explosions barely move Commander Keen and the boss brain, which now have the original's mass.

- The hero makes their death sound when shot in Doom II's cast call.

- Pictures whose columns share post data now decode correctly, fixing diagnostic checker textures in some WADs.

- Preserve distant sound effects on map 8.

- Correct OPL carrier and additive modulator attenuation.

- Correct OPL music pitch by raising it one octave to match DMX.

- Ignore mouse input while the quit sound plays so a click cannot reopen the menu.

- Match Doom’s spacing below “Entering” and above “Finished!” on intermission screens.

- Reduce classic sky fade arithmetic in the scene shader.

- Intel Tiger Lake GT1 on Vulkan uses CPU culling to avoid the measured slower GPU path.

- Wide barriers with missing step textures now show the floor or ceiling behind them.
  When different flats meet the barrier, the view determines which one shows.
- Maps with zero-length BSP partitions now load, including REKKR E1M5, E3M5 and E3M6.
- A room beyond a zero-length partition no longer draws a second copy of a neighbouring room's
  floor and ceiling when its own walls already bound them.
- Overlapping masked and translucent walls draw in the correct order across zero-length BSP partitions.
- A line without the two-sided flag is a solid wall even if it has two sides, as in the original.
  Its middle texture was cut to the opening between the sectors, and could leave a hole.
- No thin gap shows between a wall and the floor or ceiling where a map's nodes file a strip of a
  room with the room behind that wall, as on MAP28 and MAP29 of Doom II.
- No thin gap shows in a floor or ceiling where a map's nodes leave a strip of a room open past the
  edge of the map.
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

## Older versions

See the [changelog history](docs/versioning/changelog-history.md) for v0.10.0 and earlier.
