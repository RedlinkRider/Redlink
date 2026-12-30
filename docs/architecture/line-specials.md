# Line and sector specials

This document records how Redlink interprets line and sector specials across games and compatibility generations, what
activates them, and what they do apart from moving planes: teleports, exits, keys and light. Doors, floors, ceilings
and platforms are in [Sector movers](sector-movers.md). The [action reference](../linedef-action-reference.md) lists
every action number.

## Source files

What a number means is in [`crates/engine/src/specials`](../../crates/engine/src/specials):

| File | Holds |
|---|---|
| `action.rs` | The typed model: triggers, actions, sector specials |
| `decode.rs`, `doom.rs`, `boom.rs` | Choosing a numbering scheme, and the two schemes |

What using, crossing or shooting a line does is in
[`crates/engine/src/activation`](../../crates/engine/src/activation):

| File | Holds |
|---|---|
| `mod.rs` | Whether a line's special accepts the activation; running it; its switch and sound |
| `use_line.rs` | Finding the lines a use reaches |
| `teleport.rs` | Teleporting the player or a monster that uses a line |

Sector light effects are in [`lights.rs`](../../crates/engine/src/lights.rs), switch textures in
[`switches.rs`](../../crates/engine/src/switches.rs), and scrolling in
[`scroll.rs`](../../crates/engine/src/scroll.rs).

## Decisions

### Specials translate into a typed semantic model

A special number means different things in different rule sets. Doom 1.2 lacks 99–141, Boom adds generalized bit-field
specials and numbered extended specials, MBF and MBF21 add more, and Heretic, Hexen, Strife and the UDMF namespaces each
number specials differently. Redlink therefore never dispatches on raw numbers in gameplay code. When `RuntimeLevel` is
built, each line and sector special is translated once into a format-independent model in `crates/engine/src/specials`.
The compatibility profile and its predicates come from [`redlink-definitions`](../../crates/definitions/src/compat.rs).

* `LineSpecial` keeps the raw number for diagnostics. It adds a `Trigger` (walk, switch, manual use, or gun; once or
  repeatable; whether players or monsters may fire it) and a `LineAction`.
* `LineAction` holds a typed action: door, floor, ceiling, platform, stairs, donut, light, teleport, exit or
  scrolling. A `DoorAction`, for example, names its target (back sector or the line's tag), kind, speed in units/s,
  wait in seconds, key lock, and what using an active door does. Numbers that the active rules do not define, and
  Boom's and MBF's that Redlink does not run yet, are `Unknown` and have no effect.
* `SectorSpecial` describes light effect, damage (amount, radiation-suit protection, level exit), secret, timed door,
  Boom friction and pushers, and whether the value is recognized at all.

Each numbering scheme has its own catalog. Today that is classic Doom (`specials/doom.rs`) and Boom generalized specials
(`specials/boom.rs`). The `decode_line_special` and `decode_sector_special` helpers select a catalog from the map format
and compatibility profile. Movers and triggers consume only the model, so one door implementation serves classic manual
doors, classic switch doors and Boom generalized doors alike.

Alternatives considered:

* **Dispatch on raw numbers per scheme**, as classic engines and PrBoom do. This is simplest for one scheme, but every
  effect would be reimplemented or branched per numbering, and compatibility differences would be spread across gameplay
  code.
* **Translate everything into ZDoom/Hexen-style parameterized specials**, as GZDoom does with its translation tables.
  This is mature and aligns with UDMF namespaces that use ZDoom numbering. But it makes a third-party numbering
  Redlink's internal API, and its untyped integer arguments give up exhaustive matching. A ZDoom-namespace translator
  can still target the typed model later.

### Map encoding, action dialect, and compatibility profile

The [game content model](game-content.md) defines these terms and their relationship to IWAD profiles and campaign
editions.

Map encoding is a property of each map. Doom binary, Hexen binary, UDMF, and Doom 64 describe how records are stored and
decoded. IWAD identity and game edition describe content and campaign defaults, not record encoding.

The action dialect determines how decoded line and sector action values are interpreted. It depends on the map encoding
and its declared action namespace or game family. The compatibility profile then selects behavior changes within an
action dialect. These are separate inputs to action translation.

Redlink currently translates Doom binary maps using its implemented Doom action tables. Hexen binary, UDMF, Doom 64,
unknown encodings, and non-Doom action game families have no configured action parameters yet. Runtime map conversion
returns an error naming the map and missing support. It does not silently treat those maps' action values as empty.

### Compatibility profiles

`CompatibilityProfile` has two axes:

* **`GameFamily`**: Doom, Heretic, Hexen or Strife. This decides which numbering exists at all. Doom, Doom II, Final
  Doom, Freedoom and Chex Quest share one line-special numbering, so IWAD differences inside the Doom family are not
  special-table differences. Map-specific behavior, such as the boss deaths that move the sectors tagged 666 and 667,
  comes from the definitions crate's boss death data, not from the special tables. A `UMAPINFO` entry can replace it with
  boss actions, which run any special of the tables but shots, teleports and locked doors, as if on the map's first line.
* **`CompatLevel`**: a named behavior profile. Historical Doom releases (Doom 1.2, 1.666, 1.9, Ultimate Doom, Final
  Doom) are variants of the Vanilla standard; Boom 2.02, MBF, MBF21 and ID24 remain distinct standards. Complevel
  numbers are port-specific aliases, not the identity of a standard.

Behavior that differs between generations is asked of the profile through a named predicate, never by comparing levels
at the call site. Implemented predicates are:

* `has_doom_1666_specials`: 99–141 exist.
* `has_generalized_specials`: Boom bit-field specials exist.
* `zero_tag_selects_untagged_sectors`: classic engines apply a tagged action on a tag-0 line to every untagged sector;
  Boom made such lines inert, except those that only change light (`P_CheckTag`).
* `shares_sector_mover_slot`: vanilla floor and ceiling movers share a sector slot. Mover ownership and zero-tag
  targeting are separate choices.
* `counts_busy_stairs`: stairs grow by a step at each busy sector they pass over and look for further tagged sectors
  only past the last step built. Boom's stairs do neither.
* `uses_up_idle_triggers`: a once-only line that is crossed or shot is used up even when it started nothing. Boom keeps
  it for another try.
* `ignores_missing_textures`: a side without a texture does not count for the shortest texture a floor moves by. Classic
  engines count it as the first texture.
* `doors_light_tagged_sectors`: a door opened through its own line lights the sectors its tag selects.
* `only_cube_monsters_telefrag`: from MBF on, a monster out of a boss cube kills what it lands on, and no other does.
* `dead_players_exit`: a dead player carried over an exit leaves the level, except under MBF's rules.
* `has_pass_use_flag`: Boom's line flag 512 passes a use on to the lines behind it.
* `line_flags`: a map's line flags without those of later standards. A level is built with these, so the rest of the
  engine tests flags without asking for the level.
* `has_mbf21_specials`: MBF21's line flags, line types and sector types exist: under its rules, and in any add-on that
  names no level, as in Helion.
* `has_texture_definition_lumps`: Boom's `ANIMATED` and `SWITCHES` lumps replace the built-in animated ranges and switch
  pairs; see [Classic scene rendering](classic-rendering.md).

The default is Doom 1.9 in the Vanilla standard. This controls action behavior only: Redlink does not impose original
vanilla map-size limits. The engine's `compatibility_for_map` switches the profile's family to Strife when the decoded
map identifies Strife data. Runtime conversion rejects unsupported encodings, including Hexen binary and UDMF. ID24
has the rules of MBF21 for now. Its own line specials work under both, as far as they are built.

`ResourceStore::compat_level` chooses the level, once for the whole WAD that holds the map. The base IWAD is Doom 1.9.
For an add-on, its own `COMPLVL` lump decides (`vanilla`, `boom`, `mbf` or `mbf21`), or else the feature set that the
[`GAMECONF` lumps](resources.md#gameconf-and-json-lumps) of the launch name. If a WAD has both itself, the newer level
counts. Without either, a `DEHACKED` lump that says `Doom version = 2021`, as those for MBF21 do, gives MBF21, and one
that [needs ID24](game-content.md#keeping-feature-sets-apart) gives ID24. Otherwise
any line or sector special that exists only from Boom on, in any of the WAD's maps, gives Boom, and the log names the
first one found. Everything else is Doom 1.9. The player cannot override the choice yet, and `UMAPINFO` does not affect
it.

`ResourceStore::compat_options` reads the options of the launch's `GAMECONF` lumps, then the WAD's own `OPTIONS` lump.
Each of its `comp_*` entries turns a behavior of the original on or off, whatever the level says, and the predicates
take it into account. `CompatOption` lists those that Redlink has a rule for; the others are left out. As in Helion,
they count from Boom's level on, where MBF itself reads the lump only under its own rules, and Doom's levels ignore it.

## Use action

`SectorMovers::use_line` traces 64 map units from the body's centre along its yaw. Lines are visited nearest first, with
ties going to the lower index. A line without a special ends the trace when it leaves no opening (one-sided, or a closed
two-sided opening). The first line with any special, known or not, ends the trace whether or not it can be used. Under
Boom rules one flagged 512 (`ML_PASSUSE`) does not, even where it leaves no opening, so one use can work several. Only
use-activated triggers (switch and manual) fire, and only from the line's front side, where the body is strictly right
of start→end. These rules follow classic behavior. A one-shot special is consumed only when its action started
something. Holding the use key does not repeat it. The app binds it to E and Space by default.

The activation code separates trigger eligibility, typed effect dispatch, and the feedback applied afterward. The use
path clears a successful one-shot and presses the switch of a successful one. A press changes the texture, clicks and,
on a repeatable line, starts the timer that changes it back, but only on a line whose front side shows a switch texture
(`RuntimeLevel::has_switch_texture`, from the pairs given when the level is built). Exit switches sound without one.
Other activation paths can apply their own feedback rules to the same effect dispatcher.

## Walk-over activation

Player movement passes every accepted [linedef crossing](actors.md#crossing-lines) to the specials. All classic
walk-over actions run from either side, except teleports, which need a crossing from the front. Under Doom 1.9 a
once-only special clears after the attempt even if no target was available; under Boom only when something started. A
repeatable one stays active. Crossing never presses a switch texture.

Monsters trigger the few walk-over actions the original allows them: door 4, lifts 10 and 88, and teleports 39, 97, 125
and 126. The last two refuse players. Boom adds more [teleports](#teleports) for them.

Boom's generalized lines run by the same rule, whichever way they are activated, and say themselves whether monsters may
activate them. A monster that walks into a generalized push or switch line it may activate uses it. Doors flagged secret
stay shut to monsters, except classic 4 and 46. Crossing or shooting a locked door without its key grunts and shows the
same message as using it.

## Shot activation

Classic shot activations 24, 46, and 47, and Boom's exits 197 and 198, run when a hitscan attack reaches their line: one
it stops at, or an open one it passes through. The player's guns, fist and chainsaw trigger all of them; monsters'
bullets trigger only 46. The switch texture changes even when no mover can start; under Boom only when something
started, except that Boom always presses 46, which Redlink does not. Missiles and splash damage do not activate lines.

## Keys

The player collects any of the six classic card and skull things within pickup reach: their boxes overlap (36 units on
each axis) and the key is at most 8 units below and 56 above the feet, whichever sector it lies in. Classic locked doors
accept either key of the requested colour. The inventory survives teleportation. Keys are taken away on leaving a level,
as in `G_PlayerFinishLevel`. Keys not spawned at the current skill cannot be collected. The game shows the pickup
message, the gold tint and the keys on the status bar; the pickup sound plays.

## Teleports

Player teleports 39 and 97 look up classic type-14 destinations by tagged sector in map order, then by thing order
within that sector. A successful front-side crossing places the player at the destination, sets yaw, resets momentum,
and holds movement and turning for 18 classic tics. The movement update drops its remaining displacement. Special 39
clears after the crossing attempt, including a backside crossing or an absent destination. Redlink rejects destinations
that cannot fit a player and skips destination things not spawned at the current skill.

The player telefrags whatever stands at the destination. Monsters teleport through the same lines and through 125 and
126, but telefrag only on MAP30; elsewhere an occupied destination stops them. Teleport fog appears where the body left
and 20 units in front of where it arrives. Each fog plays the teleport sound from itself.

[`activation/teleport.rs`](../../crates/engine/src/activation/teleport.rs) teleports the player and
[`actors/teleport.rs`](../../crates/engine/src/actors/teleport.rs) every other body, by the line's `TeleportAction`.
Under Boom rules a teleporter can be a switch, 174 or 195: the player uses it, and a monster that walks into it does so
too unless the line is secret. It presses its switch only when the body arrives.

Boom's silent teleports, 207 to 210 and for monsters alone 268 and 269, leave no fog, sound or pause. The body keeps its
height above the floor, and its momentum turns with it. As in Boom, it turns by the line's angle less the destination's,
plus 90 degrees. Walking straight over the line it thus comes out facing as the destination does only when that is
square to the line; at other angles it turns the opposite way. Helion does the same. Like Boom, a silent teleport does
not check that the player fits. Source: `EV_SilentTeleport`.

The line-to-line teleports, 243, 244 and 262 to 267, take the body to another line at the same place along it, turned as
that line is to the first. It leaves by the front of that line, or in the reversed 262 to 265 by the back. Its height is
kept above the higher of the two floors there. The player arrives as far past the exit line as past the entry, goes on
with the rest of the tic's move, and is drawn as if walking on, so that the teleport does not show; Helion does the
same. A player without room there, a monster and a voodoo doll arrive on the line itself, as in Boom, nudged by up to
10/65536 of a unit to its right side. Source: `EV_SilentLineTeleport`.

## Exits

Classic exits 11 and 51 request the normal and secret routes on switch use and consume the switch. Walk exits 52 and 124
request those routes without clearing the line. Boom's 197 and 198 request them when the player shoots the line, and
are consumed. ID24's 2069 to 2074 (crossed, used or shot, each once, to the next or the secret map) also leave behind
what the player carries, who starts the next map as in a new game. The status bar shows the old inventory until the
level is gone. The engine retains the first request until the host consumes it. The app
freezes simulation and releases the active map scene as soon as it accepts a campaign exit, then advances the profile's
intermission and mounted-resource map transition. It keeps the final intermission page visible while the next map loads.

## Colored sectors

ID24's lines 2075 to 2081 give the sectors with their tag a colormap: 2075 from the start of the level, 2076 to 2081
when the player crosses, uses or shoots them, once or again and again. The upper texture of the line's front side names
the colormap for 2075 and for a line set off from the front, the lower one from the back. A name of no colormap, or no
name, clears it. If several lines 2075 have the same tag, the last one counts.

The engine keeps the line and its side for each sector (`RuntimeSector::colormap`), also in saved games, and
`redlink-scene` finds the colormap they name. The renderer [draws them](classic-rendering.md#decision-the-colormaps-of-sectors-are-rows-after-the-games).

## Music changes

ID24's lines 2057 to 2068 and 2087 to 2098 change the music when the player crosses, uses or shoots them. The upper
texture of the line's front side names the song when it is set off from the front, the lower one when from the back.
Songs of 2057 to 2062 and 2087 to 2092 start over when they end; the others play once and leave silence. A name that no
WAD has changes nothing. Neither does a line without a name, but 2087 to 2098 then bring back the map's own song.

The engine does not know songs: `TicOutcome::music_changes` tells which line was set off and from which side, and the
app (`session/music.rs`) finds the song. A name counts as the lump itself, without the new names a DeHackEd patch gives.
Of a line and the `IDMUS` cheat the last one counts, until the level ends or starts again. Saved games keep the song.

## Sector light effects

Sector types that animate light start an effect when `SectorMovers` is created, and the effects advance in the same
fixed steps as movers. They write `RuntimeSector::light_level`; rendering reads the live value (see [Classic scene
rendering](classic-rendering.md)).

* **Random flicker** (type 1) alternates between the sector's light and its darkest neighbour's: bright for 1 or 65
  tics, dark for 1 to 8.
* **Strobes** (types 2, 3, 4, 12, 13) stay dark for 15 (fast) or 35 (slow) tics and bright for 5. Synchronized types
  start together; the others start after 1 to 8 tics. A strobe with no darker neighbour blinks to black.
* **Glow** (type 8) ramps at 280 light units per second between the two lights and turns around before a step that would
  reach either.
* **Fire flicker** (type 17) every 4 tics dims the full light by 0, 16, 32 or 48, bounded below by the darkest neighbour
  plus 16.

Tic durations are converted to seconds and rounded to whole steps, so they are exact at the default 35 Hz and at any
multiple of it; at other rates a one-tic duration can be off by up to half a step. Random timing draws from the
[level's random numbers](player-movement.md#world-tic-and-gameplay-randomness), not from a reproduction of the classic
random table, so the sequence differs from the original while the distribution of durations is the same.

## Linedef lighting

Classic specials 12 and 80 set tagged sectors to the brightest adjacent light. In sector order, the first positive
result also supplies the remaining targets, as in the released source. Under Boom rules each gets its own
(`first_brightest_light_goes_to_all`). Special 104 dims targets to the lower of their
current light and their neighbours' light, reading each target's neighbours when it runs. The remaining light settings
are 255 (13, 81, 138) and 35 (35, 79, 139). The switch variants 138 and 139 press their button even if no sector matches
the tag. Special 17 starts a slow strobe in each target without an active mover and clears that sector's special.
Existing animated effects and linedef lighting both write the live sector light.

## Light transfer

Lines 213 and 261 light the floor or the ceiling of the sectors with their tag by the sector in front of the line, for
as long as the level runs (`floorlightsec`, `ceilinglightsec`). Maps use them for glowing lava in a dark cave or for
sunlight on the floor below an opening. Changes of that sector's light show at once. If several lines light one plane,
the last on the map counts.

`RuntimeLevel::borrowed_lights` lists these planes, and the mesh
[names the lending sector](classic-rendering.md#sector-lighting) for them. Walls keep their own sector's light. Things,
actors and the player's weapon take the light halfway between the floor's and the ceiling's
(`RuntimeLevel::light_on_bodies`), as `R_Subsector` does and, for the weapon, MBF.

## Translucent lines

Line 260 makes the middle texture of the two-sided lines with its tag translucent, on both sides, and without a tag its
own (`translucent_lines`). They cover 66% of what lies behind them, Boom's default (`tran_filter_pct`).
[Translucency](classic-rendering.md#translucency) says how they are drawn.

Boom's line may name a table of mixed colors, a lump of 64 KiB, in place of its middle texture. The name counts as no
texture, and the lines mix as the table says. Without one, a `TRANMAP` of the WAD replaces the 66%.

## Sky transfer

MBF's lines 271 and 272 give the sectors with their tag the upper texture of their front side as sky, instead of the
map's; the last such line on the map counts (`sky_transfers`). Line 272 draws the texture mirrored, as Doom draws its
own skies, and 271 as it is. The side's offsets place the sky, and what scrolls or animates the side's texture moves it.
A side without an upper texture leaves the map's sky.

[Skies of their own](classic-rendering.md#skies-of-their-own) says how they are drawn. The lines work under Boom rules,
too: nothing else has their numbers there.

## Shifted and turned flats

ID24's lines 2048 to 2056 place the flats of the sectors with their tag, from the start of the level (`placed_flats`):

| Lines | Effect |
|---|---|
| 2048 to 2050 | shift the picture in the line's direction, by its length |
| 2051 to 2053 | turn it by the line's angle about the map's origin |
| 2054 to 2056 | both |

The first of each three places the floor, the second the ceiling, the third both. Several lines on one sector add up,
and a line without a tag does nothing, as in Helion. The specification has the texture coordinates shifted first and
then turned; scrolling adds to the shift. The lines work wherever MBF21's do, because maps for MBF21 use them too.

## Deep water

Line 242 gives the sectors with its tag a second floor and ceiling: those of the sector in front of it, their control
sector, wherever they move (`RuntimeLevel::control_sector`). The last such line on the map counts, and tag 0 stands for
every sector without a tag, as in Boom (`heightsec`). Bodies stand on the sector's own floor and pass through the second
one, the surface. [Deep water](classic-rendering.md#deep-water) says how it is drawn. It changes four more things:

* **Sight.** Two bodies don't see each other if the surface, or the second ceiling, lies between them and one of them
  stands in the sector (`P_CheckSight`). One that reaches through it sees both sides. This holds for monsters and
  explosions, not for shots.
* **Carrying.** A floor that carries takes along every body whose feet are below the surface, even one that swims or
  flies (`T_Scroll`).
* **Friction.** The floor's friction counts up to the surface, as in MBF (`P_GetFriction`).
* **Wind and currents.** Wind is full with the feet above the surface, half while wading and none with the eye below. A
  current pushes everything up to the surface (`T_Pusher`).

**Deviation:** where Boom compares two bodies with the second ceiling, it adds the height of one to the feet of the
other. Redlink uses each body's own height, as Helion does. Decorations that hang under water stay where they are.

## Scrolling

A line that scrolls needs no trigger: `SectorMovers` starts its scrollers with the level, as Boom's `P_SpawnScrollers`
does, and they run until it ends. Doom has one, 48. Boom adds one the other way (85), one that moves a wall by its own
texture offsets each tic (255), and three series of five, which scroll what has the line's tag in the line's
direction, by a 32nd of its length:

* the constant series (250 to 254) scrolls every tic;
* the displacement series (245 to 249) scrolls by that speed for each unit the floor and ceiling of the sector in
  front of the line move, added up, so it stands still when they do and scrolls back with them;
* the accelerative series (214 to 218) adds that to a speed it keeps.

MBF21 adds one line for each of the three (1024 to 1026). They scroll the other walls with the tag, not turned to them,
by an eighth of the texture offsets of the line's own front side.

ID24 adds five lines that scroll both sides of a wall the same way across the map: 2082 and 2083 scroll the line's own
walls left and right as 48 and 85 do, seen from the front, and 2084 to 2086 those with the tag as 1024 to 1026 do.

Each scroller keeps the offset it has reached, apart from the map's own offsets, and `SectorMovers::scroll_offsets`
gives them all, interpolated like plane heights. A line that scrolls other walls turns its direction to each of them:
what runs along the wall moves the texture sideways, and what runs into it moves it up or down. The renderer
[draws them](classic-rendering.md#scrolling-textures) from a table.

A floor carries every body that reaches into its sector. A step looks up the sectors of a body once for all scrollers,
as maps like the first of Eviternity II have thousands of them.

A floor that carries adds 3/32 of its speed each tic to the momentum of every body that stands on it, even one that
only reaches into its sector. Against the friction of a floor that settles at the speed of the floor. It carries the
player, voodoo dolls, monsters, corpses, barrels, items and decorations, but nothing in the air, nothing that flies, and
no player who passes through walls. Scrollers run after the monsters and before the planes, so they see a control
sector's move one tic later, as in Boom.

Items and decorations are plain map things that never move, except the [loose things](../glossary.md#redlink-terms):
those that reach a floor that carries when the level starts, and [items a patch brings to life](actors.md#definitions).
An actor stands for each from then on, so the rules for moving, falling, blocking, picking up and saving actors serve
them too. Hanging decorations never touch the floor.

## Friction

A line 223 sets the friction of the sectors with its tag, read once when the level starts. Its length gives two values
(`P_SpawnFriction`): the share of its momentum a body keeps each tic, and the thrust it gets from pushing off. A line
over 100 units long makes ice, which keeps more and thrusts less. A shorter one makes mud, which keeps less and thrusts
less, but gives up to eight times the thrust as the body speeds up. At 100 units the floor is all but normal. The bit in
the sector's type switches the friction on, and a line that changes the type switches it with that.

`RuntimeLevel::friction_under` finds the friction for a body: the lowest among the floors it touches and doesn't stand
above, so mud counts before ice. Bodies in the air, those that fly and those that pass through walls have the normal
one. This is MBF's form for every profile that has line 223. In Boom, friction works on players alone.

* The player's thrust shrinks on both. The view bobs by the effort: on ice as elsewhere, in mud less.
* A monster takes shorter steps in mud. On ice, a step that fits adds a quarter of itself, times the thrust, to the
  momentum, which then moves the monster.
* Whatever slides on the floor keeps its momentum by the floor's friction.
* A player on ice who hits a wall faster than 4 units per tic, and closer to head-on than to along it, bounces off with
  half the momentum and a grunt (`P_HitSlideLine`). So does a voodoo doll. Otherwise they slide along the wall as usual.
* Any other body that slides into a wall on ice keeps what runs along it, and half of the rest, turned away
  (`P_XYMovement`). One-sided lines, steps and low openings count as walls; a line that only blocks stops the body.

**Deviation:** MBF moves a monster on ice by its full step, which runs the lines it crosses, and then puts it back. In
Redlink a line runs when the momentum carries the monster over it. A bounce ends the tic's move, where MBF tries the
rest of a move over 15 units and may bounce again.

## Wind, currents and points

Lines 224 to 226 push the bodies near the sectors with their tag, from the start of the level (`P_SpawnPushers`). Each
is as strong as its line is long, and works while the sector's type has the pusher bit. `Pushers` in `pushers.rs` adds
the push to the momentum of the bodies once per tic, after the scrollers and before the planes.

* **Wind** (224) blows in the line's direction, a 128th of its length each tic. It is full in the air and half on the
  floor.
* **A current** (225) pushes as hard, on the sector's floor alone.
* **A point** (226) needs a thing in the sector: 5001 pushes away from itself and 5002 pulls. Of several, the last on
  the map counts. It reaches twice the length of the line, for bodies that see the thing, and weakens with the square of
  the distance.

Wind and currents move the player and voodoo dolls, never monsters, as in Boom, MBF and Helion. A point moves
everything alive that can be shot, as in MBF. In Boom, points move the player alone and weaken evenly with the
distance. Nothing pushes a body that passes through walls.

**Deviation:** a body exactly on the point stays where it is. The original's angle between two equal points sends it
due east or west.

## Compatibility status

The engine tests named below are in `crates/engine/src`. `activation/tests/` has one file each for keys, switches,
teleports and Boom's triggers. Lights, switch textures and the decoding in `specials` have their own `tests.rs`. The
status of what moves is in [Sector movers](sector-movers.md#compatibility-status).

* **Partial**: classic Doom line-special translation (1–141) and sector types (1–17) under the Doom family.
  * Evidence: `specials/decode/tests.rs` checks that every classic number
    except the unused 78 and 85 is defined; that Doom 1.2 lacks 99–141;
    triggers and monster permissions against the released source; door
    targets, speeds, waits and every key colour; and sector effects.
  * Measured (not committed) by translating every map of DOOM1.WAD
    (contributor-supplied shareware) and Freedoom 0.13 `freedoom2.wad`: 427 and
    3,256 special lines, with zero unknown line specials and zero unrecognized
    sector specials. Every map's scene built with the movable-sector set.
  * Every classic number has a typed action that runs. See the [action inventory](../linedef-action-reference.md).
* **Partial**: Boom generalized line specials (0x2F80–0x7FFF) and generalized sector bits.
  * MBF21's sector bits 12 and 13, floors that kill players or walking monsters at once, exist under its rules.
    Evidence: `player/tests/damage.rs` and `actors/damage/tests.rs`.
  * Every generalized family decodes and runs. `doors.rs`, `floors.rs` and `ceilings.rs` in `movers/tests/`, and
    `movers/platform/tests.rs`, cover every target, speed and change.
* **Partial**: Boom's numbered line specials.
  * The [action reference](../linedef-action-reference.md#boom-numbered-linedefs) lists the numbers that run.
    `specials/decode/tests.rs` checks their triggers against Boom's reference; `ceilings.rs` and
    `floors.rs` in `movers/tests/` cover the actions Doom lacks.
  * Every number has an action (`specials/decode/tests.rs`).
* **Partial**: classic sector light effects (types 1, 2, 3, 4, 8, 12, 13 and 17, and the same effects in Boom
  generalized sector types).
  * Evidence: `crates/engine/src/lights/tests.rs` covers strobe
    timing at three rates, the black fallback, the random start window, the
    glow trace at the classic rate and its bounds at a finer one, flicker
    durations, fire-flicker values and interval, and frame-partition
    independence.
  * Exclusion: the original's exact random sequence.
* **Implemented**: light transfer, Boom's 213 and 261.
  * Evidence: `level/light_transfer/tests.rs` covers the lines and the light on bodies; the mesh tests in
    `redlink-render` cover the light of planes, and where a sky closes beside borrowed light.
* **Partial**: translucent lines, Boom's 260.
  * Evidence: `level/translucent_lines/tests.rs` covers the lines; the mesh tests in `redlink-render` cover how they are
    cut and ordered, and its `tests/blending.rs` the colors drawn before walls and sprites, from both sides.
  * Exclusion: a table is reduced to two shares, so single colors can differ from those it lists.
* **Implemented**: sky transfer, MBF's 271 and 272.
  * Evidence: `level/sky_transfer/tests.rs` covers the lines; in `redlink-render`, the mesh tests cover the surfaces and
    `tests/transferred_sky.rs` the texels drawn with offsets, scrolling and both directions.
* **Implemented**: shifted and turned flats, ID24's 2048 to 2056.
  * Evidence: `level/flat_placement/tests.rs` covers the lines; in `redlink-render`, the mesh tests cover deep water and
    `tests/texture_scroll.rs` the texels drawn on floors and projected floors.
* **Implemented**: deep water, Boom's 242.
  * Evidence: `level/deep_water/tests.rs` covers the lines and sight; the tests of `scroll`, `level/friction` and
    `pushers` cover how it moves bodies.
* **Implemented**: scrolling, Doom's 48 and Boom's 85, 214 to 218 and 245 to 255, MBF21's 1024 to 1026 and
  ID24's 2082 to 2086.
  * Evidence: `scroll/tests.rs` covers each kind of surface and series, three rates, and who is carried; the renderer's
    `tests/texture_scroll.rs` covers the texels drawn on walls, hung textures, floors and projected floors.
* **Implemented**: friction, Boom's 223 with its sector bit, in MBF's form.
  * Evidence: `level/friction/tests.rs` covers the values of a length, footing, the lowest floor and the sector bit;
    the tests of `player`, `actors/momentum`, `actors/chase` and `actors/voodoo` cover how each body moves and bounces.
* **Implemented**: wind, currents and points, Boom's 224 to 226 with their sector bit, points in MBF's form.
  * Evidence: `pushers/tests.rs` covers the strength of each, three rates, who is pushed, reach, sight and
    the sector bit.
* **Implemented**: classic linedef lighting over player crossing or switch use, as listed above. Engine tests cover the
  brightness settings, slow strobe and sector special clearing, and a light button with no target.
* **Implemented**: colored sectors, ID24's 2075 to 2081.
  * Evidence: `level/sector_colormap/tests.rs` covers lines, sides, restarts and saved games; `sector_colormaps/tests.rs`
    of `redlink-scene` the names; `tests/sector_colormaps.rs` and `tests/gpu.rs` of the renderer the drawn colors.
* **Implemented**: music changes, ID24's 2057 to 2068 and 2087 to 2098.
  * Evidence: `specials/decode/tests.rs` covers the lines, `world/tests.rs` the sides, and the app's
    `session/music/tests.rs` the songs.
* **Implemented**: exits that reset the inventory, ID24's 2069 to 2074.
  * Evidence: `specials/decode/tests.rs` covers the lines, `world/tests.rs` what the player takes along, and
    `actors/boss_death/tests.rs` such an exit as a boss action.
* **Unsupported**: Heretic, Hexen, Strife and UDMF special numbering. Their specials translate to `Unknown`.

## References and provenance

* Classic triggers, monster permissions, door speeds, waits, key colours and sector types were derived from id
  Software's released Doom source (linuxdoom-1.10, GPL-2.0) by reading its special dispatch functions.
* Doom 1.2 versus 1.666 availability comes from the Unofficial Doom Specs 1.666. Its trigger columns contain known
  errors (for example 105 and 111, and the manual target of 46), so the source was preferred where they disagree.
* Boom generalized bit layouts and parameters come from the prboom-plus sources (GPL-2.0-or-later).

Only facts were used; no code was copied or translated.
