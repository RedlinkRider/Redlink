# Sector movers

This document records how doors, floors, ceilings, platforms and elevators move: how they are scheduled, how moving
planes reach the renderer, and what each does. How a line's number becomes an action, and what activates it, is in
[Line and sector specials](line-specials.md).

## Source files

What moves is in [`crates/engine/src/movers`](../../crates/engine/src/movers), which takes its fixed steps from
[`clock.rs`](../../crates/engine/src/clock.rs):

| File | Holds |
|---|---|
| `mod.rs` | `SectorMovers`, its state and questions about it |
| `step.rs`, `boss_death.rs` | The movers' part of a world tic; what a map's last boss starts |
| `door.rs`, `floor.rs`, `ceiling.rs`, `platform.rs`, `elevator.rs` | Starting and stepping each kind of mover |
| `occupants.rs` | Who stands in a moving sector: crushing, fitting, riding a floor |
| `surfaces.rs` | What can move, change or scroll on a map, for the renderer |

`SectorMovers` also keeps the state of the lights, the switch textures and the [scrollers](line-specials.md#scrolling).
[`world_tic.rs`](../../crates/engine/src/world/world_tic.rs) runs one world tic, as a list of named parts in order.

## Decisions

### Fixed-step movers on the world tic

Sector movers advance in whole fixed steps of the classic 35 Hz [world
tic](player-movement.md#world-tic-and-gameplay-randomness), `SimulationRate::DEFAULT`. Mover behavior is defined in
seconds and map units per second; classic values are converted once at the special-definition boundary (`2 units/tic`
becomes 70 units/s; a 150-tic wait becomes 150/35 s). Tests also run movers at other `SimulationRate` values, to keep
that behavior rate-independent.

For a given rate, results do not depend on frame timing. Elapsed frame time enters a step accumulator that accepts at
most 0.25 s per frame (the app passes at most 0.1 s); frame times summing to a step boundary within rounding error reach
it. The renderer receives plane heights interpolated between the last two steps by the accumulator's remainder.

A `World` counts the tics due on the movers' clock and runs each after the player's move.
The snapshot and actor diagnostics can use `World::tick_without_player_movement` to skip
player movement and pickup checks while advancing the rest of the world. Boom and
DEHACKED compatibility checks use the full `World::tick`, even with zero input. Each world
tic runs, in this order: the player's damage and weapon, the monsters and other actors, what the
monsters activated, their hits on the player, the moving planes, the lights, and the switch textures. The order decides
which random number each part draws, so it must not change by accident.

Alternatives considered:

* **A configurable 70 Hz default.** Movers used it until the world tic decision. It halved mover step latency, which
  interpolation already hides, and would have left actors either rounding classic durations or on a second clock.
* **Pure elapsed time, as the player's movement had then.** This needs no interpolation, but the order of discrete
  events (a door reaching a body, a wait expiring) would vary slightly with frame partition. That weakens the
  reproducibility that actors, saves and Redlink-defined demos need. Player movement has since moved to the 35 Hz tic
  too; see [Player movement](player-movement.md).

Known limitation: collision reads the latest step while the view shows interpolated heights, up to one step behind.
Mover steps see the player through a small engine-private occupant contract, `MoverOccupant`: position, feet height,
radius, whether it is alive, the opening at its position, its standing height, following a floor and taking damage. The
movers do not need the player's inventory or activation state. Actors are checked directly: living ones block planes
that do not crush, and those on a floor ride it, corpses and items too. Both rules count every actor that reaches into
the sector, if only with its edge, and put it on the highest floor it reaches (`P_ThingHeightClip`).

### Plane heights live on the GPU

Scene vertices no longer bake final heights. Each `SceneVertex` names the sector plane it follows (`VertexHeight`). An
optional limit from another plane makes a wall span collapse rather than invert when planes pass each other. An optional
`TextureAnchor` describes classic pegging: `v = (anchor height + offset - y) / texture height`. The renderer uploads a
`[floor, ceiling]` table for every sector to a read-only storage buffer and resolves height and `v` in the vertex
shader. A frame whose table changed costs one small buffer write. Unchanged frames upload nothing.
`SceneVertex::resolve` is the CPU reference for the shader and is unit-tested.

Spans with no height at load time are normally omitted. They are emitted when a bounding plane belongs to a sector an
implemented special can move, such as a closed door's tracks. This keeps static maps' geometry unchanged.

Alternatives considered: rebuilding and re-uploading the whole scene on any change (simplest, but its cost grows with
map size), or rewriting per-sector vertex ranges (adds bookkeeping without removing CPU work). The table also serves
lifts, crushers and floor movers without changing the vertex format.

Requirement: vertex-stage storage buffers. These are part of wgpu's default limits on every currently selected native
backend; a downlevel WebGL2 target would need a uniform or texture fallback.

## Doors

Implemented door paths:

* **Manual doors** act on the line's back sector: classic 1, 26–28, 31–34, 117 and 118, and Boom generalized doors with
  push triggers. Monsters can open special 1, unless the line is flagged secret.
* **Switch doors** act on every idle sector carrying the line's tag: classic 29, 42, 50, 61, 63, 99, 103, 111–116 and
  133–137, and Boom generalized switch doors. A switch that starts something exchanges its texture, and a repeatable one
  changes back after one second; see [Classic scene rendering](classic-rendering.md).
* **Walk-over and shot doors** act on tagged sectors too: 2–4, 16, 75, 76, 86, 90 and 105–110 by crossing, 46 by a shot.
* **Locked doors** need the card or skull of their colour; see [Keys](line-specials.md#keys).
* **Timed doors** belong to a sector, not a line: sector type 10 closes 30 seconds into the level, and type 14 opens
  after five minutes.

Classic doors travel at 70 units/s, or 280 units/s for blazing doors. They wait 150/35 s; close-then-open doors wait 30
s. Boom generalized doors decode their own speed (2, 4, 8 or 16 units per tic) and delay (1, 4, 9 or 30 s). Opening
doors rise to the lowest ceiling among sectors sharing a two-sided line with them, less 4 units. Reaching past the
target snaps to it, including when the target is below the current ceiling. A snap downwards that would leave an
occupant less than its height of room is undone, and the door carries on as if it had arrived, as the classic mover
does. Close-wait-open doors return to their starting ceiling. A blazing door sounds again as it shuts, but not under
Boom rules (`blazing_doors_sound_twice`).

A closing door that would leave a body less than its height of room restores its previous height. Close-only doors then
hold; every other kind reopens. Doors never crush. Using an active manual door does what its source rules say: classic
raise doors reverse, and Boom generalized doors ignore the use. A classic open-and-stay use restarts the active door as
an open-and-stay door, where classic engines start a second, competing mover.

Under Boom rules (`doors_light_tagged_sectors`, Boom's `comp_doorlight`) the tag of a manual door's line selects sectors
to light: at each step they get a light between the darkest and brightest around them, as far as the door is open. This
is MBF's gradual form, `EV_LightTurnOnPartway`, for Boom maps too; Boom itself switches the light when the door arrives.
A tagged sector's own current light counts as one around it, so without a darker neighbor it does not dim again.

## Ceilings

Classic ceiling specials 41 and 43 lower to the floor. Specials 44 and 72 stop eight units above it and slow to one
eighth speed on an obstructed descending step. These four leave occupants unharmed. Stops 57 and 74 suspend matching
ceiling movers and preserve their slot. Special 40 first starts a raise to the highest neighbouring ceiling, then tries
to lower the floor. The shared classic slot admits the ceiling only. Boom's special 40 only raises the ceiling, its
walk-over 151 does both, and its switches 166 and 186 lower the floor only when no ceiling could start.

Boom's generalized ceilings (0x4000 to 0x5FFF) are the same movers with other values. They reach the highest, lowest or
next neighboring ceiling, the highest neighboring floor, their own floor, the height of the shortest upper texture, or
24 or 32 units, up or down, at 35, 70, 140 or 280 units per second. On arrival they change their own flat and the sector
special as generalized floors do, by the neighbors' floors when the target is one. A crushing one comes down on a body
and damages it; its last step is taken back when the body has no room. The others wait at the body at full speed.
Source: `EV_DoGenCeiling`. A sector without neighbors keeps its height, where Boom counts from 32,000.

## Crushers

Classic crusher specials translate to typed ceiling or floor actions. Ceiling crushers 6, 25, 49, 73, 77 and 141 lower
to eight units above the floor and cycle back to their starting height; 6 and 77 move at twice the normal 35 units per
second. The silent crusher, 141, plays its stop sound at each reversal. A normal-speed crusher slows to one eighth once
it squeezes a body and gets its speed back at the bottom; 6 and 77 never slow. 57 and 74 stop a ceiling, and a later
crusher action with the same tag lets it go on the way it went. Under Boom rules that uses up a once-only line, too.
Floor crushers 55, 56, 65 and 94 stop eight units below the lowest neighboring ceiling. While a living player or actor
is squeezed, a crusher applies 10 damage every 4 classic tics, as the original does, draws blood and keeps moving.
Barrels do not bleed, as in Helion; the original's do. Ordinary doors and noncrushing planes stop or reverse when a
living player or actor is squeezed. One in the air does not stop a ceiling until it has no room left; the ceiling pushes
it down first.

Boom's generalized crushers (0x2F80 to 0x2FFF, `EV_DoGenCrusher`) are ceiling crushers at 35, 70, 140 or 280 units per
second. The two slower ones slow at a body. A silent one makes no sound at all, not even at the turns. They also run
when crossed: Boom's `P_CrossSpecialLine` leaves the crusher range out, so that crossing such a line does nothing there
until MBF21.

A body is squeezed when it reaches into the moving sector, if only with its edge, and the floors and ceilings it reaches
leave less room than its height, as `P_ThingHeightClip` decides. Each time a ceiling comes down or a floor rises,
corpses squeezed there turn into gibs and dropped items vanish, also when a living body then sends the plane back.

Under Boom rules planes hold at what is in their way (`planes_hold_at_obstacles`, Boom's `comp_floors`): a rising floor
stops at its own ceiling and a sinking ceiling at its floor, a crushing floor waits below the body it damages instead of
moving through it, and a floor goes down even from under a body that is stuck. Source: `T_MovePlane`.

The mover's fixed-step clock converts the classic damage interval to elapsed time, so the damage cadence does not depend
on render-frame timing.

## Floor movement

Classic special 58 raises each idle tagged floor by 24 map units at 35 units per second. The floor uses the same fixed
steps and render height table as doors. A successful step carries a body standing on the effective floor, including
where the body overlaps a two-sided line. A step that would leave less than standing clearance is undone. Classic
profiles share a mover slot per sector. Boom and later profiles allow a floor and door to own separate planes.

Height-based floor actions also raise to the lowest adjoining ceiling (capped by the sector ceiling), raise to the next
higher floor, lower to the lowest or highest adjoining floor, or raise by a fixed offset. Turbo moves travel at 140
units per second. Turbo lowering adds 8 units to a different destination height. A lower-to-highest action with no
adjacent sector has no target in Redlink. The source's fixed sentinel is outside this model.

Specials 30 and 96 raise by the shortest lower texture height found on either side of an adjoining two-sided line. Level
construction caches this height from texture definitions without composing pixels. A missing lower texture uses classic
texture index zero; under Boom rules it does not count (`ignores_missing_textures`), and without any the distance is
32,000 units, so that the floor rises to its ceiling. If no height is available under classic rules, no floor starts.
Redlink avoids the original fixed-point sentinel in that case.

Floor specials 59 and 93 copy the triggering front sector's floor flat and sector special when the floor starts.
Specials 37 and 84 record the first neighbour at the lowest destination height when the floor starts and apply its flat
and special on completion. The engine owns the live floor flat. The renderer keeps each floor or ceiling whose flat
can change in batches of its own and shows the replacement there. A replacement sky material selects sky projection for
that plane.

Boom's generalized floors (0x6000 to 0x7FFF) are the same movers with other values. They reach the highest, lowest or
next neighboring floor, the lowest neighboring ceiling, their own ceiling, the height of the shortest lower texture, or
24 or 32 units, up or down, at 35, 70, 140 or 280 units per second. A target the wrong way is reached at once, as in
Boom's `T_MovePlane`. On arrival they can take the flat, and take or clear the sector special, of the activating line's
front sector or of the first neighbor at the target height; without such a neighbor nothing changes. A pushed line moves
the sector behind it, and any other the tagged ones. Source: `EV_DoGenFloor`. One case differs from Boom, which counts
from a height of -32,000 when there is nothing to measure from: a floor without neighbors does not move to its highest
one.

## Classic platforms

Platforms implement `DownWaitUpStay`, blazing `DownWaitUpStay`, perpetual raise, and stop/resume:

| Action | Specials | Trigger |
|---|---|---|
| Down, wait, return and stay | 10, 21, 62, 88 | `10` walk once; `21` switch once; `62` switch repeat; `88` walk repeat |
| Blazing down, wait, return and stay | 120–123 | `121` walk once; `122` switch once; `123` switch repeat; `120` walk repeat |
| Perpetual raise | 53, 87 | `53` walk once; `87` walk repeat |
| Stop platforms | 54, 89 | `54` walk once; `89` walk repeat |

These actions select sectors by line tag. A down-wait-up platform descends to the lowest surrounding floor, clamped to
its current height, waits three seconds, returns to its starting height and finishes. Its normal speed is 140 map units
per second; the blazing form travels at 280. Perpetual platforms travel at 35 units per second between the lowest and
highest surrounding floors, with each bound clamped to the current height. They start up or down by the level's
random numbers, wait three seconds at each endpoint, and continue until stopped.

Rising platforms do not crush: an obstructed upward step reverses downward; a blocked downward step retries. A final
step that cannot maintain body clearance is rolled back but still counts as arrival, following the classic plane mover.
Platforms carry a body standing on the moving floor. The stop actions preserve the current phase, including a remaining
wait. A perpetual raise action first resumes stopped platforms with its tag, then starts movers in any other idle tagged
sectors. Classic sectors share one owner slot across doors, floors and platforms; Boom profiles allow a door and
floor-plane mover to run together. Busy sectors are skipped.

One-shot crossing platforms consume their line after the crossing attempt. A switch platform changes its texture only
when it started a mover; a repeatable switch returns after one second. The renderer includes platform target sectors in
movable-sector geometry so zero-height spans needed during motion are present before a platform starts.

Boom's generalized lifts (0x3400 to 0x37FF, `EV_DoGenLift`) are the same platforms with other values. They go down to
the lowest neighboring floor, the next lower one or the lowest neighboring ceiling and return, or travel perpetually.
They move at 70, 140, 280 or 560 units per second and wait 1, 3, 5 or 10 seconds.

Boom's 211 and 212 toggle a floor: it jumps to its ceiling without a sound, and back at the next toggle. In between the
platform is in stasis, so a perpetual lift line with the same tag toggles it, too, and a toggle restarts a stopped
perpetual lift. A body in the way keeps the floor down, but the toggle counts as done. Source: `toggleUpDn`.

Raise-and-copy platforms 14, 15, 20, 22, 66–68 and 95 copy the front flat when they start. The next-higher-floor
variants also clear the target sector special. These platforms rise at 17.5 units per second and finish on arrival. If
blocked, they can descend to their starting floor and retry after one simulation step. The original source leaves the
lower bound unset for these variants. Under Boom rules they stay down after a body sent them back
(`changing_platforms_retry`). Special 47 starts one when a shot hits its line.

Classic stairs start at tagged sectors and follow front-to-back, two-sided links in map line order while the floor flat
matches the seed sector's flat. Specials 7 and 8 build 8-unit steps at 8.75 units per second. Specials 100 and 127
build 16-unit steps at 140 units per second. Under Doom's rules a busy matching neighbour still adds one step to the
height, and tagged sectors before the last step built start no stairs of their own. Boom has neither defect
(`counts_busy_stairs`, Boom's `comp_stairs`), and its stairs of 16 units crush (`fast_stairs_crush`). The renderer
prepares the reachable stair chain, including different branches that can become reachable after a floor transfer.

Boom's generalized stairs (0x3000 to 0x33FF, `EV_DoGenStairs`) build steps of 4, 8, 16 or 24 units up or down, at 8.75,
17.5, 70 or 140 units per second. They may go on into floors with another flat, and need no two-sided flag between
steps. No step can be used for such stairs again before the whole chain is done. Each run of a line that is not pushed
turns its direction around, by changing the number of the line, which saved games keep.

Classic donut special 9 uses the tagged hole's first boundary to find the ring, then the ring's first outward-facing
opening to find the model sector. The ring rises and the hole lowers to the model floor at 17.5 units per second. The
ring takes the model flat and clears its sector special on arrival. Both floor slots must be free. Invalid boundaries or
a busy ring leave both sectors untouched.

## Elevators

Boom's 227 to 238 move the floor and ceiling of a tagged sector together at 140 units per second, and keep their
distance: up or down to the next neighboring floor, or level with the floor in front of the line, which calls the
elevator there. Both planes must be idle. The plane ahead moves first, and the other only if a body did not stop it, so
a cabin less than one step taller than its rider stays put. Source: `EV_DoElevator` and `T_MoveElevator`.

## Compatibility status

The engine tests named below are in `crates/engine/src`. `movers/tests/` has one file each for ceilings, doors, floors
and monsters at doors, with the shared rooms in `movers/tests.rs`; platforms and elevators have their own `tests.rs`.
Switches and keys are tested in `activation/tests/`.

* **Implemented**: height-based classic floor actions triggered by crossing, switch use or a shot. Engine tests cover
  destination and speed, grounded following at three rates, obstruction and retry, switch completion, and classic versus
  Boom sector ownership.
* **Implemented**: classic platforms. Engine tests cover the lift cycle with a grounded player, stop and resume during
  motion and a wait, and an immediate flat change with the next-higher floor as the destination.
* **Partial**: classic crushers, with the known differences listed under [Crushers](#crushers).
* **Partial**: manual, switch-activated, and classic walk-over doors as listed above.
  * Evidence: `doors.rs`, `monsters.rs`, `switches.rs` and `keys.rs` in those folders cover target height, cycle
    timing at three rates, frame-partition independence, reopening on an occupant, an undone downward snap onto an
    occupant, passage, reach, blocking, back-side use, reverse and ignore reuse, consumption, blazing speed, tagged
    switches, busy targets, the vanilla and Boom zero-tag difference, decoded generalized parameters, close-wait-open
    doors, timed doors and monsters' door use. Scene tests cover spans that exist only for movers, live pegging and
    collapse limits.
  * Measured (not committed) with a headless probe against every classic
    manual door line in DOOM1.WAD and Freedoom 0.13 `freedoom2.wad`. The probe
    used each door from 24 units in front, ran the movers for 2 s, then held
    forward for 1 s:
    * DOOM1: 110 of 110 doors opened. 109 opened tall enough for the body and
      were crossed.
    * Freedoom: 480 of 491 opened. In the other 11, the probe's start position
      hit a different line first. 471 opened tall enough. 456 were crossed;
      12 of the remaining 15 started the body overlapping a wall. The doors
      that do not open tall enough follow the classic lowest-neighbouring-ceiling
      rule; for example, Freedoom MAP11 has neighbours only 4 units above the
      door floor.
  * Walking tests cover crossing from both sides with accepted movement,
    tagged motion, and once-only consumption versus repeatable behavior
    when targets are busy or missing.
  * A headless render test (`crates/render/src/tests/door_pegging.rs`) draws
    generated doors closed, partly open, open and with a lowered floor. It
    compares every texture row of the upper, lower and track walls, with each
    pegging flag on and off, with rows worked out from `R_StoreWallRange`. It
    passed on Vulkan (NVIDIA). It is skipped where no adapter starts, and does
    not cover WebGL2 or textures of another height than 128.
  * E1M1's door at line 151 was also inspected closed, opening, open and
    closing with `redlink dev snapshot` (DOOM1.WAD, view 1395,-2470, angle
    -15, `--use 151 --tics` 1, 18, 45 and 205) on 2026-12-21: the texture
    moves with the door's lower edge and the tracks stay in place.

## References and provenance

The sources are those of the [line and sector specials](line-specials.md#references-and-provenance).
