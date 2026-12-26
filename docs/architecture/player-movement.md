# Player movement and runtime-level architecture

This document records the implemented player locomotion and level runtime. A player can traverse classic Doom geometry
with body collision, steps, floors, ceilings and falling. It applies to engine-owned simulation and map runtime state,
not renderer mesh construction or window event handling.

## Decisions

* Player movement runs on the [classic tic](#world-tic-and-gameplay-randomness) (decided 2026-12-09): tic commands with
  classic forward, side and turn amounts, run and strafe; thrust only on the ground; classic friction, stop speed and
  gravity; view height with landing squat, step-up smoothing and bob; and weapon bob. It still makes no
  demo-compatibility claim. Thrust, the momentum cap, friction, the stop speed, gravity, the view height, view bob and
  weapon bob run once per tic. Each tic's move follows the original's whole moves and wall sliding by default; with
  `classic_wall_sliding` off, it is split into bounded map-space substeps of half a unit.
* Mouse turning follows Helion's model. Mouse yaw and pitch gathered since the last tic are added to the rendered view
  every frame, without lag or interpolation; the next tic command applies them to the player, so aim and movement use
  them from that tic on. Keyboard turning goes through the tic. The camera position, view height and keyboard turning
  interpolate between tics.
* With mouselook, the default, vertical mouse motion changes pitch. Pitch only aims the player's shots and missiles when
  autoaim finds no target, as Helion does; level, as in the original, when the view is centred. Turning Options > Mouse
  Controls > Mouselook off levels the view and ignores vertical motion, giving the classic view. The free-flight camera
  still pitches.
* While the strafe key is held in the player view, horizontal mouse motion adds side movement at the classic mouse
  scale. The engine retains it across updates with no elapsed tic and consumes it on the first tic, even if the strafe
  key is released before then. Additional tics in the same update do not repeat it. Free-flight keeps mouse yaw.
* Options > Mouse Controls > Lookstrafe sends horizontal mouse motion to side movement even when the strafe key
  is released, as in UZDoom. It is off by default and works with either Mouselook setting.
* Options > Mouse Controls > Double Click to Use makes a double click of the mouse button bound to forward or strafe a
  use (`G_BuildTiccmd`). The app passes the held buttons in `PlayerCommand` and `World` counts the clicks once per tic,
  for a dead player too. The original always does this; Redlink leaves it off by default. Keys never count.
* The engine owns gameplay state and `PlayerCommand`. The dependency-free `redlink-input` crate represents
  device-independent actions, held state, and per-update camera input. The app maps winit events to actions and builds
  player commands from the sampled input. The renderer consumes a view derived from the player state.
* Simulation and collision use `f64` Doom map coordinates `(x, y, z)`. The application performs checked, finite,
  in-range conversion to the renderer's `f32` coordinate space at the final camera adapter. An unrepresentable pose does
  not corrupt the last valid camera.
* `DecodedMap` remains validated, immutable decoded content. `RuntimeLevel` is an engine-owned conversion with immutable
  topology, mutable sector planes, and an engine-owned collision index. `MapScene` remains renderer-facing geometry; it
  is not the gameplay source of truth.
* `RuntimeLevel` rebuilds a 128-unit collision line grid from validated linedefs rather than trusting source `BLOCKMAP`
  data. Candidate queries are deduplicated in linedef order. Lines and queries that would overflow or span an excessive
  number of grid cells use a safe full-line fallback. Tests compare indexed results with an all-linedef oracle.
* Blocking Doom map decorations use a second 128-unit spatial index. Their source collision radius gives them a square
  box, and movement slides along its sides. They are infinitely tall for every body but missiles (see [compatibility
  flags](../compatibility-flags.md)); their height and floor-or-ceiling origin matter only when that flag is off or for
  missiles. Nonblocking decorations and pickups do not obstruct movement. Other map formats do not inherit Doom
  collision rules.
* The implemented player body is a square box of radius (half side) 16, height 56 and maximum step 24 map units, with
  the eye 41 units above the feet. The camera derives its map position and yaw from the body. Its pitch does not affect
  collision. These choices do not promise historical fixed-point arithmetic or demo playback.
* A line touches the body when it crosses the body's square box, as `PIT_CheckLine` tests with `P_BoxOnLineSide`: when
  the smallest square around the centre that touches the segment is smaller than the radius less a 1/65536-unit
  contact margin. Classic Doom lets a body rest exactly flush against a line, but its fixed-point positions almost
  never are, so a passage exactly as wide as the body stops it in practice. The margin is the original's position step:
  it absorbs floating-point rounding, yet a body hugging a wall stays too far from flush to enter such a passage.
* Point lookup descends into a BSP node's right child for points strictly on the partition's right-hand side and into
  its left child otherwise, including points on the partition. A zero-length partition always leads to the right
  child, as in Doom's `R_PointOnSide`. Both children still have to exist.
* Player spawn selects the map start matching a `DoomPlayerNumber` from the current Doom map. Duplicate starts for a
  slot resolve to the last thing in map order, matching classic Doom. The current single-player app selects slot one and
  keeps that slot when restarting after death.

## World tic and gameplay randomness

The world advances on one fixed 35 Hz tic, Doom's original rate. Sector movers, actor state machines, actor and
projectile movement and weapon states all step on it in one order per tic. The renderer draws positions and plane
heights interpolated between the last two tics. Classic values stay in tics, in data and in behavior code, so timing can
be checked directly against the reference behavior. The player moves inside the same tics, before the rest of the
world, and its camera is drawn between tics by the same fraction as the planes and things, so the view never steps
against the world; see [Decisions](#decisions).

Gameplay randomness comes from a seeded `fastrand` generator: one stream per level, reset on a new game, yielding bytes
0–255 like Doom's `P_Random`. Chances and ranges documented in classic terms, such as a pain chance out of 256, keep
their meaning and distribution. Gameplay draws from it at the points the reference behavior does; presentation effects
do not use it. Every draw goes through one engine type, `GameplayRandom` on the runtime level, so the source can later
be split into independent streams without changing behavior code. A new game reseeds it with a fixed seed.

Alternatives considered:

* **A configurable rate with values in seconds**, as sector movers used at 70 Hz until this decision. It is exact only
  at multiples of 35. Per-tic momentum, friction (×0.90625 per tic) and projectile collision granularity only
  approximate the original at other rates, and every ported function needs converted constants. Interpolation already
  provides smoothness, so a higher rate buys little.
* **A 70 Hz clock with actors acting every second step.** Exact, but a Redlink-specific hybrid kept only for lower mover
  latency.
* **A separate actor clock beside the mover clock.** Exact, but two clocks leave the order of events within a frame
  arbitrary.
* **Doom's original 256-entry random table.** Synchronizing historical demos requires the original sequence
  and draw order. The current generator does not reproduce them. Revisit this choice for demo playback after
  resolving the table's provenance.
* **A generator written for Redlink.** The standard library has none, and `fastrand` is small, dependency-free, MIT or
  Apache-2.0 licensed and seedable; nothing here needs more.
* **A generator split into named streams**, as UZDoom uses behind 0–255 outputs. The single entry point keeps this
  option open.

Doom's `d_main.c` defines the reference tic. NeuroDoom (one `simulate` per tic) and room4doom (35 Hz accumulator with
sub-tic interpolation) confirm the model; UZDoom also runs at 35 tics per second and uses its own generator rather than
the original table.

## Runtime ownership and data flow

```text
decoded WAD map --> RuntimeLevel --> PlayerBody update --> camera adapter
       |                |                  ^                 |
       +--> MapScene ---+                  |                 v
                                  PlayerCommand <--- app   renderer
```

`RuntimeLevel` holds linedefs with front/back sector references, validated BSP nodes and subsector-to-sector
associations for point lookup, mutable floor/ceiling heights, the player-one start and the rebuilt line grid. Lines and
sectors carry specials and tags translated under the level's compatibility profile. Sector movers change plane heights
through fixed-step engine operations described in [Sector movers](sector-movers.md); collision reads
the current heights on every query, so an opening door admits the body without further coupling.

Every decoded map thing is copied into `RuntimeLevel` with its map-order index, position, height, angle, editor type,
normalized spawn flags, and containing sector. The index is a stable identity while the level lives; the retained thing
records stay static, with collected state tracked separately. Classic Doom skill selection filters map things through
the easy, medium, or hard spawn flag. The filter applies to monsters, supported static thing rendering, pickups,
solid-decoration collision, and teleport destinations. Nightmare shares hard-skill thing eligibility, as in the
original, and adds [fast monsters and respawning](actors.md), which `--fast` and `--respawn` switch on at any skill.
Things flagged as multiplayer-only are never spawned, because only single player exists; player starts are exempt, as in
Doom. Nor are things the game lacks, which its [IWAD profile](iwad-identification.md) lists: only Doom II's games place
the MegaSphere. The original also places it in Doom but refuses to give it. Player-one start selection, key pickups, and
teleport destinations are derived from this shared representation. Map formats with different thing semantics retain
their raw type identifiers but do not gain Doom actor behavior from this conversion.

Dynamic runtime actors have a separate arena and generation-checked `ActorId`. Map thing indices remain immutable level
references; removing an actor invalidates its ID, and reusing a slot advances its generation. The actor body stores map
position, feet height, radius, height, solidity and grounded state. It also stores hit points. Damage reduces health to
zero without removing the actor or invalidating its ID; dead actors no longer block movement or movers. Spawn and pose
updates require finite bounds and a point inside the map. Classic Doom monsters and barrels are instantiated as dynamic
actors when a new level attempt starts. Their definitions and behavior are in [Actor architecture](actors.md).

`query_position` accepts a body pose and optional actor to ignore. It reports geometry constraints, the lowest nearby
floor, contacted lines, and the nearest overlapping solid dynamic actor. `line_crossings` returns every crossed line in
travel order; the specials keep those with an action. These are read-only query results for movement, pickups and
triggers.

Player movement treats solid dynamic actors as square box obstacles, and sector doors, ceilings and floors include solid
actors in clearance checks. Grounded actors standing on a successfully moving floor are carried with it. `trace_actors`
provides ordered hits on actor boxes along a 3D segment for hitscan attacks; weapon behavior remains separate from
damage application.

For every classic Doom map, the app resolves supported static editor numbers through
`engine::things::doom_thing_appearance`. Each definition keeps its spawn sprite, floor-or-ceiling placement, source
object height where needed, and whether the object blocks, using the original Doom 1.10 [`info.c` object
definitions](https://github.com/id-Software/DOOM/blob/master/linuxdoom-1.10/info.c) as reference data. Static scenery
and pickups are drawn as world sprites. Solid decorations block the player. Key, health, armor, ammunition, power-up and
weapon pickups update engine-owned player state and are removed from the world-sprite instances once collected. As in
`P_CheckPosition`, which touches things before it tests the walls, the body also picks up what it reaches at a position
a move tried but was refused, such as an item in a niche behind a step too high to climb. Supported static Doom spawn
cycles advance from level tics. Actor sprites are drawn from the actors' current states and angles, in one of the eight
Doom rotations. Unknown type IDs stay in the retained map snapshot until a feature-specific definition exists.

## Health and sector damage

The player begins with 100 health. Damage applies green or blue armor absorption, then invulnerability, and cannot
reduce health below zero. A dead player takes no damage. Radiation suits fully protect against fully-protected sector
types and do not protect against type 11. Against partial-protection types each hit gets through with a chance of
5 in 256; the number is drawn every tic, as in the original. Classic floor hazards deal damage on every 32nd tic of
level time while the player stands on the floor, so the phase follows the level clock as in `P_PlayerInSpecialSector`.
Type 11 turns god mode off, requests the normal level exit at 10 health or less, and while the player's centre is in it
no damage takes the last point of health (`P_DamageMobj`). Crushers deal 10 damage every four tics while the player is
squeezed.

The player chooses the PLAYPAL palette the view is drawn with (`view_palette`, from `ST_doPaletteStuff`). The damage
count, or a fresh berserk's red, which fades from 12 by one every 64 tics, picks a red palette: one per eight counts
rounded up, so the first red palette is never shown, as in the original. Otherwise the bonus count, 6 per pickup and
fading by one per tic, picks a gold palette, and a radiation suit with more than 128 tics left, or blinking in its last
128, picks the green one. Both counts fade only while the player lives.

`RuntimeLevel` does not keep the `DecodedMap` it was built from. Runtime geometry and actors are derived from it, and
the few original facts the level reads later (the map format, each sector's ceiling flat, each line's front sidedef) are
copied onto its own state. A future feature that needs another original value copies it the same way.

The application owns the active `World`, which holds the `RuntimeLevel`, its sector movers and the `PlayerBody`;
gameplay state changes through the world's operations. The app maps physical input to `redlink-input` actions and
state, then translates routed movement axes and yaw into engine-owned `PlayerCommand` values before calling
`World::advance`. While a menu is open, the screen melts or the world is frozen, the app pauses the world with
`World::set_paused`. Each advance turns and aims the player at once, then runs every tic that is due: movement and
crossings, then the use action, then the [world tic](sector-movers.md#fixed-step-movers-on-the-world-tic) with the
player's weapon, the actors, the movers and the lights; last it reports an exit request. A use waits for the next tic.
Since the player and the world take turns on every tic, frames of any length play the same. The body stores its feet
position, horizontal and vertical velocity, yaw and grounded state. The application derives a renderer camera from the
body's eye position. Camera pitch does not affect movement or collision, only the aim of shots that autoaim finds no
target for; body yaw drives movement.

When player health reaches zero, the app returns to the player's view, discards gameplay and camera input, and levels
the view pitch. The engine lowers the eye and turns the body, one tic at a time; see
[below](#collision-and-movement-contract).

Pressing Use while dead starts a fresh attempt of the same map from the in-memory runtime data. The level restores its
original lines, sector planes, key pickups and uncollected map things, removes dynamic actors, and resets its mover
clock. A newly spawned `PlayerBody` restores default health, armor, ammunition, powers and keys; the automap's explored
lines, marks, and view are reset too. The level restores itself from its own state, so this path does not read the WAD
or decode the map again.

The crossing-aware player update checks for keys and pickups at the starting position and again before dispatching
crossings for each accepted substep. The motion-only update leaves those interactions to its caller. Gameplay can
observe linedef crossings after each accepted horizontal substep, including a slide. A crossing requires a side change
and a hit on the finite linedef. Redlink reports hits in travel order and breaks ties by linedef index. The callback
runs before the next collision query and can stop the remaining movement if an action relocates the body.

## Collision and movement contract

`check_position(level, destination)` is a pure query for the current player cylinder. It examines the destination
radius, obtains containing-sector bounds, and considers grid-selected line candidates. It returns whether the body fits,
the effective floor and ceiling over every touched two-sided line, the nearest blocking line and its reason, and the
lines that imposed floor or ceiling constraints. Equally near blocking lines resolve to the lowest line index. The
lowest nearby floor, which monsters use to refuse drop-offs, comes from `query_position`.

One-sided lines, explicitly blocking lines, closed openings and openings below body height reject movement. For each
traversable two-sided contact, the effective floor is the highest opening bottom and the effective ceiling is the lowest
opening top. This handles bodies spanning several sectors without making the renderer responsible for collision.

Horizontal movement applies grounded thrust, then tries the tic's move, then friction. As in `P_XYMovement`, a grounded
body with no move in its command stops when its momentum before friction is below the stop speed on both axes. Airborne
commands preserve horizontal momentum. For 18 tics after a teleport the command neither turns nor thrusts the body, but
momentum, friction, the view height and bob still run. Successful movement may step onto a floor at most 24 units above
the feet when the body still fits. The feet stay where they are until the tic's vertical move, as in `P_ZMovement`: it
raises feet below the floor to it and lowers the view height by the same amount, so the eye does not jump, then falls by
the momentum. A body starting to fall drops 2 units in its first tic and gains 1 per tic after. Landing faster than 8
units per tic squats the view by an eighth of the landing speed. While grounded, the view height moves by its change
each tic and the change grows by a quarter unit, so the view rises back to 41 units, never below half of that
(`P_CalcHeight`). The grounded state is derived from the resolved position after every move and after the vertical move.

View bob follows `P_CalcHeight`. Each tic the bob is a quarter of the squared momentum per tic, at most 16, and a
grounded view rises and falls by half of it on a sine of 20 level tics. Under Boom rules only the part of the momentum
that came from the player's own moves counts, as in MBF, so nothing that carries or pushes the player bobs the view.
Boom itself bobs by the whole momentum. The drawn eye stays 4 units below the ceiling. A
ready weapon sways by the full bob on a 64-tic cycle, sideways on a cosine and down on the sine's magnitude, as
`A_WeaponReady` does; it keeps its offset while it fires. The app draws the weapon between world tics. A chainsaw hit
makes the next tic's command a straight lunge forward of move 100, beyond the usual limit of 50, as `MF_JUSTATTACKED`
does in `P_PlayerThink`.

A dead player still moves by its momentum, slows by friction and falls, as the original's map object does. Each tic its
view height sinks by 1 unit to 6 and it turns 5 degrees toward where its killer stood; the pain flash fades only once it
faces the killer, or when there is none (`P_DeathThink`).

By default the player moves and slides as the original does (`classic_wall_sliding`, see [compatibility
flags](../compatibility-flags.md)). Each tic's momentum is tried in one move, or in two halves when it exceeds 15 toward
positive x or y (`P_XYMovement`, `positive_moves_split_only`). A rejected move traces from the three leading corners of
the box along the momentum and takes the nearest line that blocks the slide: a one-sided line seen from its front, or a
two-sided line whose opening is too low, too short or too high a step; the blocking flag is not tested
(`PTR_SlideTraverse`). The body moves 1/32 short of that line, and the rest of the momentum turns along it, with the
original's approximate length on lines that are not axis-aligned (`P_HitSlideLine`). That becomes the new momentum.
After two such tries, or when no line is found, as against a thing, the body tries the whole momentum along y and then
along x, keeping its momentum (`P_SlideMove`). Corners therefore catch the box and walls slow it. Unlike the original,
the corner traces test the line segments rather than their whole lines.

With the flag off, a rejected displacement slides at full speed. The constraint is the blocking line, or otherwise the
line that raised the floor beyond a step, or the line that lowered the ceiling below body height; an unreachable floor
is considered before a low ceiling because the ceiling test assumes the body stands on the destination floor. The slide
removes the displacement and velocity components that point into the line. Contact inside the segment uses the line's
perpendicular, so the body slides along the line. A segment end touches a side of the box, so it pushes along that
side's axis: the box catches on a door jamb as the original's does, rather than gliding around it. One substep may slide
along up to four constraints. It stops, and the body loses its horizontal velocity, when no responsible line opposes the
displacement or when sliding along one constraint would re-enter an earlier one, which is a concave corner.

Thrust, friction, the momentum cap, gravity, the limit on elapsed time and the substep bounds are engine gameplay
parameters with focused tests. Changing them is gameplay behavior, not a rendering adjustment.

### Movement speed

Walking adds 25 × 2048 / 65536 = 0.78125 units per tic of momentum and running 1.5625 (`P_MovePlayer`). Friction then
keeps 0.90625 of it (`P_XYMovement`), so on open ground each tic settles at `thrust / (1 - friction)`: 8.33 units
walking and 16.67 running, or 291.7 and 583.3 units per second. The cap of 30 units per tic is out of reach of a single
held key. Helion's source has the same constants and the same order: cap, move, then friction. Boom's
[ice and mud](line-specials.md#friction) change both numbers.

Measured on `nuts.wad` MAP01 with `redlink dev world-sim` at `--at 1024,-416`, the distance between runs of 150 and 151
tics is 8.3333 units with `--forward 0.5`, which is walking, and 16.6664 with `--forward 1`.

## Scope

The implemented traversal slice includes validated player-one spawn, walking, strafe, yaw, grounded damping,
floor/ceiling clearance, 24-unit steps, falling, landing, wall response, renderer-derived camera placement and explicit
`--dev-free-flight` free flight. The `N` debug key toggles free flight during a session; turning it off resumes the
physical player at the saved position. The ordinary launch path uses the physical player.

The `IDCLIP` and `IDSPISPOPD` cheats are separate from free flight: the physical player keeps walking, falling and
taking damage, but its moves skip every wall and thing test, cross no special lines and pick nothing up, taking the
floor and ceiling of the sector under its centre (`CF_NOCLIP`, `MF_NOCLIP` in `P_CheckPosition` and `P_TryMove`).

The current implementation excludes jumping, crouching, slopes, 3D floors, portals, polyobjects and historical demo
synchronization. Monsters
and weapons are described in [Actor architecture](actors.md), and the specials that movement triggers in [Line and
sector specials](line-specials.md). Free flight is a developer mode, not the normal player controller.

## Future pressure

Slopes, 3D floors and portals will require a richer floor/ceiling
query; they must not make `MapScene` gameplay state.

## Verification

Headless tests cover BSP point lookup orientation and validation, mutable sector state, line and thing collision-grid
queries and overflow fallback, blocking and nonblocking Thing movement, infinitely tall things, large-coordinate
precision, starts without room, flush contact, nearest-blocker reporting, blocking reasons, line bounds, raised-floor
headroom interaction, classic and full-speed wall sliding, sliding around a segment end, exact-width doorways, step and
ceiling constraint selection, concave corners, ledge departure, gravity and landing, long-frame anti-tunnelling,
grounded acceleration and release friction, strafe direction, eye height, elapsed-time clamping, non-finite inputs,
speed limits, and equivalent command streams at 30, 60, 144 Hz and irregular frame partitions. Application tests cover
`--dev-free-flight` and checked player-camera conversion.

The measurements below are dated evidence. They were taken before movement ran on the tic and before classic wall
sliding became the default, so they describe the full-speed slide that `classic_wall_sliding` off still uses, in small
substeps.

The collision response was additionally measured, not committed as a test, with a headless random walk over all 68 maps
of Freedoom 0.13: held forward input with a random heading each second, eight 30-second episodes per map. It recorded no
body trapped in every direction, no frame with the body overlapping a blocking line or outside its floor and ceiling,
and 11 of 16320 seconds without progress while an enterable position lay ahead; the inspected cases were concave
corners. The same walk over the 32 maps of Ancient Aliens v1.2 mounted on `freedoom2.wad` also recorded no trapped body
and no overlap, with 8 of 7680 such seconds. Contributor-supplied IWAD traversal checks remain required before broader
Doom compatibility claims.

Collision there rejects a whole displacement substep instead of advancing to the point of contact, so the distance at
which a body comes to rest against a line varies by up to one substep. While movement still followed elapsed time,
replaying one timed command stream over the Freedoom maps at 30, 144 and 240 Hz against 60 Hz gave a median end-position
difference of 0.11 map units after four seconds and 1.1 units at the 90th percentile. Movement on the 35 Hz tic removed
that dependence on the frame rate.

## References and provenance

Classic Doom/DoomGeneric `p_map.c` and `p_user.c` are behavior references for clearance, stepping, thrust and player
view separation. NeuroDoom's Rust physics decomposition is a compact structural reference; room4doom is an edge-case
reference for opening clearance and changing sector bounds. Crustywad informs the policy that malformed optional
`BLOCKMAP` data is not an authority for runtime collision.

These sources are consulted for observed behavior and design only. Redlink implements its own Rust APIs and tests.
UZDoom is GPLv3 and is design pressure for future slopes, 3D floors and portals only: its code, translations and derived
structure must never be copied into Redlink. Commercial IWADs remain contributor-supplied manual-test inputs and must
not be committed.
