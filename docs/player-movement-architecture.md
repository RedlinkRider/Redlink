# Player movement and runtime-level architecture

This document records the implemented first playable locomotion slice: a player
can traverse static classic Doom geometry with body collision, steps, floors,
ceilings and falling. It applies to engine-owned simulation and map runtime
state, not renderer mesh construction or SDL event handling.

## Decisions

* Simulation uses elapsed time supplied by the application. It is **not**
  required to run at Doom's 35 Hz and makes no historical demo-compatibility
  claim. The application bounds frame elapsed time, and the player update also
  rejects non-finite state and clamps its accepted elapsed interval.
* Ground movement uses elapsed-time damped thrust toward a bounded target
  speed. One-millisecond command segments keep thrust, gravity and transitions
  between grounded and airborne motion responsive and stable across common
  frame partitions. These segments are numerical integration, not a fixed
  simulation tick. Collision displacement is independently split into bounded
  map-space distances with a finite substep count.
* The engine owns gameplay state. SDL converts physical input into semantic
  player commands; the renderer consumes a derived view and never moves the
  player.
* Simulation and collision use `f64` Doom map coordinates `(x, y, z)`. The
  application performs checked, finite, in-range conversion to the renderer's
  `f32` coordinate space at the final camera adapter. An unrepresentable pose
  does not corrupt the last valid camera.
* `DecodedMap` remains validated, immutable decoded content. `RuntimeLevel` is
  an engine-owned conversion with immutable topology, mutable sector planes,
  and an engine-owned collision index. `MapScene` remains renderer-facing
  geometry; it is not the gameplay source of truth.
* `RuntimeLevel` rebuilds a 128-unit collision line grid from validated
  linedefs rather than trusting source `BLOCKMAP` data. Candidate queries are
  deduplicated in linedef order. Lines and queries that would overflow or span
  an excessive number of grid cells use a safe full-line fallback. Tests
  compare indexed results with an all-linedef oracle.
* The implemented player cylinder has radius 16, height 56 and maximum step 24
  map units. The camera derives its map position and yaw from the body while
  pitch remains presentation-only. These choices do not promise historical
  fixed-point arithmetic or demo playback.

## Runtime ownership and data flow

```text
decoded WAD map --> RuntimeLevel --> PlayerBody update --> camera adapter
       |                |                  ^                 |
       +--> MapScene ---+                  |                 v
                                  PlayerCommand <--- SDL   renderer
```

`RuntimeLevel` holds linedefs with front/back sector references, validated BSP
nodes and subsector-to-sector associations for point lookup, mutable
floor/ceiling heights, the player-one start and the rebuilt line grid. Sector
planes are mutable from the outset even though player movement currently treats
them as static; the mutation API is reserved for later lifts, doors and
crushers.

The application owns the active `RuntimeLevel` and `PlayerBody`, but gameplay
state changes through the engine player's update operation. SDL input is
reduced to `PlayerCommand` axes and yaw before it reaches the engine. The body
stores its feet position, horizontal and vertical velocity, yaw and grounded
state. The application derives a renderer camera from the body's eye position;
camera pitch does not affect collision, while body yaw drives movement.

## Collision and movement contract

`check_position(level, destination)` is a pure query for the current player
cylinder. It examines the destination radius, obtains containing-sector bounds,
and considers grid-selected line candidates. It returns whether the body fits,
the effective floor and ceiling, a stable blocking line and reason, and the
lines that imposed floor or ceiling constraints. Drop-off and crossed-line
reporting for actors and specials remain future work.

One-sided lines, explicitly blocking lines, closed portals and openings below
body height reject movement. For each traversable two-sided contact, the
effective floor is the highest opening bottom and the effective ceiling is the
lowest opening top. This handles bodies spanning several sectors without
making the renderer responsible for collision.

Horizontal movement applies damped grounded thrust and release friction, then
tries bounded displacement substeps. Airborne commands preserve horizontal
momentum. A rejected displacement projects velocity and displacement onto the
actual constraining line so the body slides along it; a blocked projected move
stops the body. Successful movement may step the feet upward only when the rise
is at most 24 units and the body still fits. Walking off a ledge is valid:
gravity moves the body until it lands. Vertical movement clamps at floors and
ceilings.

Acceleration, grounded damping, gravity, speed, elapsed-time limits and
substep bounds are engine gameplay parameters with focused tests. Changing
them is gameplay behavior, not a rendering adjustment.

## Scope

The implemented traversal slice includes validated player-one spawn, walking,
strafe, yaw, grounded damping, floor/ceiling clearance, 24-unit steps, falling,
landing, wall response, renderer-derived camera placement and explicit
`--noclip` free flight. The ordinary launch path uses the physical player.

It excludes jumping, crouching, slopes, 3D floors, portals, polyobjects,
actor-to-actor collision, pickups, line specials, moving sectors, combat, and
historical demo synchronization. Pitch may remain a presentation feature, but
must not change body movement. Noclip is a developer mode, not the normal
player controller.

## Future pressure

Actor contact should extend the position-query contract and add explicit
runtime identities only when dynamic actors arrive. Successful movement will
need crossed-line information for triggers. Moving sectors must update runtime
plane heights through explicit simulation operations, define how grounded
bodies follow floors, and handle floor/ceiling convergence and crushing.
Slopes, 3D floors and portals will require a richer floor/ceiling query; they
must not make `MapScene` gameplay state.

## Verification

Headless tests currently cover BSP point lookup and validation, mutable sector
state, collision-grid equivalence and overflow fallback, large-coordinate
precision, spawn clearance, blocking reasons, portal bounds, raised-floor
headroom interaction, wall sliding, ledge departure, gravity and landing, long-frame
anti-tunnelling, grounded acceleration and release friction, elapsed-time
clamping, non-finite inputs, speed limits, and equivalent command streams at
30, 60, 144 Hz and irregular frame partitions. Application tests cover
`--noclip` and checked player-camera conversion. Broader generated-map and
contributor-supplied IWAD traversal checks remain required before broader Doom
compatibility claims.

## References and provenance

Classic Doom/DoomGeneric `p_map.c` and `p_user.c` are behavior references for
clearance, stepping, thrust and player view separation. NeuroDoom's Rust
physics decomposition is a compact structural reference; room4doom is an
edge-case reference for portal clearance and changing sector bounds. Crustywad
informs the policy that malformed optional `BLOCKMAP` data is not an authority
for runtime collision.

These sources are consulted for observed behavior and design only. Redlink
implements its own Rust APIs and tests. UZDoom is GPLv3 and is design pressure
for future slopes, 3D floors and portals only: its code, translations and
derived structure must never be copied into Redlink. Commercial IWADs remain
contributor-supplied manual-test inputs and must not be committed.
