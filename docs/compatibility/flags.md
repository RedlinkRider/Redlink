# Compatibility flags

Single engine quirks that a profile can switch. "Vanilla" below means the Doom 1.9 executables; see the
[vanilla target](status.md#vanilla-target). They live in `CompatibilityFlags`, part of `CompatibilityProfile`
(`crates/definitions/src/compat.rs`). **Options > Compatibility** exposes switches with named counterparts in other Doom
source ports. Selecting a switch explains the behavior it controls. Changes apply to the running game and are kept in
`redlink.cfg`.

| Options switch | Source-port counterpart |
| --- | --- |
| Arch-vile ghosts | MBF21 `comp_vile`, GZDoom `compat_vileghosts` |
| Hitscan blockmap | Part of GZDoom `compat_hitscan`, which also changes the hit test |
| Blocklink misses | none |
| Infinitely tall things | GZDoom `compat_nopassover` |
| Sky color under invulnerability | MBF21 `comp_skymap` |
| Hall of mirrors | the reverse of Helion's `ClearScreen` |
| Positive movement splitting | DSDA-Doom `comp_moveblock` |
| MAP30 monster telefrags | MBF21 `comp_telefrag` shares the enabled behavior. Redlink's off setting disables monster telefrags entirely. |
| Sounds cut on removal | GZDoom `compat_soundcutoff` |

The F12 debug menu exposes ghost monsters, extended slide lines, corpse sliding, and shots through floors and ceilings.
Both menus share the ghost monster state.

[MBF21 OPTIONS](https://github.com/doom-cross-port-collab/mbf21/blob/master/docs/options.md) ·
[GZDoom compatibility flags](https://github.com/ZDoom/gzdoom/blob/master/src/d_main.cpp) ·
[DSDA-Doom movement](https://github.com/kraflab/dsda-doom/blob/master/prboom2/src/p_mobj.c)

| Flag | Default | Implemented |
| --- | --- | --- |
| `hitscan_thing_diagonal` | off | yes |
| `blockmap_hitscan_miss` | on | yes |
| `blocklink_misses` | off | yes |
| `infinitely_tall_things` | on | yes |
| `classic_wall_sliding` | on | yes |
| ghost monsters | on | yes, outside the profile |
| `sky_unaffected_by_invulnerability` | on | yes |
| `nightmare_refuses_cheats` | on | yes |
| `positive_moves_split_only` | on | yes |
| `monsters_telefrag_on_map30` | on | yes |
| `slide_traces_whole_lines` | on | yes |
| `corpses_slide_off_steps` | on | yes |
| `shots_pass_through_planes` | off | yes |
| `hall_of_mirrors` | on | yes |
| `lost_soul_limit` | on | yes |
| `sounds_cut_on_removal` | off | yes |

## `hitscan_thing_diagonal`

- **Vanilla:** a hitscan or autoaim line tests a thing along the diagonal of its square box, corner to corner
  (`PTR_ShootTraverse`, `PTR_AimTraverse`).
- **Modern ports:** test the whole box.
- **Redlink:** enabling the flag uses the classic diagonal intercept for autoaim and bullets. Shots still respect actor
  height.
- **Default:** off, the whole box.
- **Boom:** no `comp_*` equivalent.

## `blockmap_hitscan_miss`

- **Vanilla:** a thing counts for a shot only through the blockmap blocks the shot crosses and the thing's centre lies
  in (`P_PathTraverse`).
- **Modern ports:** most keep it, as a side effect of the blockmap.
- **Redlink:** player shots, autoaim and monster bullets walk the blocks from the `BLOCKMAP` header's origin, or from 8
  units below and left of the lowest vertex when the lump is missing, up to the original's 64 blocks.
- **Default:** on, as the owner chose to reproduce it.
- **Boom:** no `comp_*` equivalent.

## `blocklink_misses`

- **Vanilla:** a movement check looks for things only in the blockmap blocks that its box, widened by `MAXRADIUS` (32),
  touches (`P_CheckPosition`). A thing wider than 32 units whose centre is in a farther block is missed, so a body can
  walk into the side of a Mancubus, Arachnotron or Spider Mastermind.
- **Modern ports:** Boom-family ports keep the original search. Helion and GZDoom link each thing into every block its
  box touches, so they find it.
- **Off:** each actor is linked to every block its box touches, as in Helion, so every touching actor is found.
- **Default:** off, as in Helion.
- **Boom:** no `comp_*` equivalent.

## `infinitely_tall_things`

- **Vanilla:** a solid thing blocks the player and monsters whatever the heights, so nothing walks over a monster on a
  lower floor or under a hanging body; only missiles compare heights (`PIT_CheckThing`).
- **Modern ports:** many let bodies pass over and under one another.
- **Default:** on, as in the original.
- **Boom:** no `comp_*` equivalent; ZDoom-family ports call it infinitely tall actors.

## `classic_wall_sliding`

- **Vanilla:** a blocked player traces from the leading corners of its box, stops 1/32 short of the nearest blocking
  line and keeps the rest of its momentum along it; failing that it moves along one axis (`P_SlideMove`). Corners catch
  the box and walls slow it.
- **Modern ports:** many keep it; some smooth it.
- **Off:** the move is projected along each wall at full speed.
- **Default:** on, as in the original.
- **Boom:** no `comp_*` equivalent.

## Ghost monsters

- **Vanilla:** an arch-vile raises a crushed corpse that has no height as a ghost monster (`A_VileChase`).
- **Boom:** restores the class's size, unless `comp_vile` is set.
- **Default:** on for maps under Doom's rules. Maps under Boom's never have ghosts, whatever the setting. It lives in
  the runtime level's `set_ghost_monsters` and has entries in Options and the F12 debug menu.

## `sky_unaffected_by_invulnerability`

- **Vanilla:** the sky is always drawn with the brightest colormap, so it keeps its colours while invulnerability turns
  the rest of the view grey (`R_DrawPlanes`).
- **Modern ports:** many turn the sky grey too.
- **Off:** the sky takes the fixed colormap with everything else.
- **Default:** on, as in the original.
- **Boom:** `comp_skymap`.

## `nightmare_refuses_cheats`

- **Vanilla:** the released executables ignore every cheat but `IDCLEV` and the automap's `IDDT` on Nightmare. The
  linuxdoom-1.10 source has the check commented out ("enabled for more debug fun"), so ports built from it differ
  (`ST_Responder`).
- **Modern ports:** Chocolate Doom refuses them as the executables do; many others allow them.
- **Off:** every cheat works on Nightmare.
- **Default:** on, as the executables behave.
- **Boom:** no `comp_*` equivalent.

## `positive_moves_split_only`

- **Vanilla:** a move of over 15 units on an axis is tried in halves only when it goes toward positive x or y
  (`P_XYMovement`). Fast bodies moving west or south test only where they land, so a fireball whose box is narrower than
  its move, such as the mancubus's, can skip a thin wall.
- **MBF:** splits moves in every direction.
- **Off:** every fast move is split, for the player, monsters and missiles.
- **Default:** on, as in the original.
- **Boom:** no `comp_*` equivalent.

## `monsters_telefrag_on_map30`

- **Vanilla:** a monster that teleports, or that a boss cube brings, kills every shootable thing and the player where it
  lands, but only when the map number is 30; elsewhere anything in the way stops a teleport, and a cube's monster
  appears anyway (`PIT_StompThing`, `A_SpawnFly`).
- **Redlink:** the map is MAP30 when its lump is named `MAP30`.
- **Off:** monsters never telefrag.
- **Default:** on, as in the original.
- **Boom:** as in vanilla. **MBF and MBF21:** monsters out of boss cubes telefrag on every map, and no others do
  (`comp_telefrag` off).

## `slide_traces_whole_lines`

- **Vanilla:** a slide trace from a leading corner of the player's box that moves 16 units or less along each axis tests
  the walls in the blockmap blocks it crosses only for which side of the wall's line, extended without end, each of its
  ends lies on (`PIT_AddLineIntercepts`). A wall that ends short of the trace can still stop the slide where its line
  would cross.
- **Modern ports:** Helion tests the wall's segment.
- **Off:** only walls the trace reaches between their ends.
- **Default:** on, as in the original.
- **Boom:** no `comp_*` equivalent.

## `corpses_slide_off_steps`

- **Vanilla:** a corpse, monster or player, that moves over 1/4 unit a tic while its floor is not its sector's floor,
  half off a step, gets no friction and keeps sliding (`MF_CORPSE` in `P_XYMovement`).
- **Modern ports:** Helion applies friction to every body on the ground.
- **Off:** friction slows corpses as it does living bodies.
- **Default:** on, as in the original.
- **Boom:** no `comp_*` equivalent.

## `shots_pass_through_planes`

- **Vanilla:** a hitscan tests only lines (`PTR_ShootTraverse`). A shot aimed into a floor or ceiling flies on through
  it until it meets a wall, and its puff appears there, then rises or falls to that sector's floor or ceiling. Autoaim
  rarely aims that way; free look does all the time.
- **Modern ports:** Helion stops the shot where it meets the floor or ceiling and puffs there, or leaves no puff on a
  sky ceiling.
- **Off:** shots stop at the floor or ceiling, which also stops them from hitting things or activating lines beyond.
- **Default:** off, as in Helion, because shots follow the view's pitch.
- **Boom:** no `comp_*` equivalent.

## `hall_of_mirrors`

- **Vanilla:** the view is never cleared. Where nothing is drawn, as on a wall without a texture, the previous frame
  stays and smears as the player turns.
- **Modern ports:** Helion does the same unless its `ClearScreen` is set.
- **Redlink:** only the world smears; the weapon, the HUD and messages do not. A new level or view size starts from a
  cleared view. Upper and lower walls without a texture are still filled with the neighbouring flat where the original's
  flood would fill them.
- **Off:** such pixels show a plain dark colour.
- **Default:** on, as in the original and Helion.
- **Boom:** no `comp_*` equivalent.

## `lost_soul_limit`

- **Vanilla:** a Pain Elemental spits no lost soul while the map holds more than 20 (`A_PainShootSkull`).
- **Boom:** spits without a limit unless `comp_pain` is set.
- **Redlink:** the Lost Soul Limit option keeps the classic limit by default. Turning it off removes the count check.
  Maps under Boom's rules have no limit, whatever the setting. Actors still use the same storage limits as other
  monsters.
- **Boom equivalent:** `comp_pain`.

## `sounds_cut_on_removal`

- **Vanilla:** removing an actor calls `S_StopSound` on it (`P_RemoveMobj`), so its sound stops at once.
- **Helion:** a sound whose actor is removed plays out from the actor's last position.
- **Redlink:** off by default, as in Helion. On, a positional sound stops when its actor is removed. Sector and
  anonymous sounds are unaffected.
- **GZDoom equivalent:** `compat_soundcutoff`.
