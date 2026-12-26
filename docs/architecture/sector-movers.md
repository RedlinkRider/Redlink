# Line specials and sector movers

This document records how Redlink interprets line and sector specials across games and compatibility generations, what
activates them, and the doors, floors, ceilings, platforms and lights they move or change. It covers how sector movers
are scheduled, how moving planes reach the renderer, and what is deliberately left out. The [action
reference](../linedef-action-reference.md) lists every action number.

## Source files

What a number means is in [`crates/engine/src/specials`](../../crates/engine/src/specials):

| File | Holds |
|---|---|
| `action.rs` | The typed model: triggers, actions, sector specials |
| `decode.rs`, `doom.rs`, `boom.rs` | Choosing a numbering scheme, and the two schemes |

What using, crossing or shooting a line does is in
[`crates/engine/src/activation`](../../crates/engine/src/activation): `mod.rs` accepts and runs the special,
`use_line.rs` finds the lines a use reaches, and `teleport.rs` teleports. What moves is in
[`crates/engine/src/movers`](../../crates/engine/src/movers), which takes its fixed steps from
[`clock.rs`](../../crates/engine/src/clock.rs):

| File | Holds |
|---|---|
| `mod.rs` | `SectorMovers`, its state and questions about it |
| `step.rs`, `boss_death.rs` | The movers' part of a world tic; what a map's last boss starts |
| `door.rs`, `floor.rs`, `ceiling.rs`, `platform.rs`, `elevator.rs` | Starting and stepping each kind of mover |
| `occupants.rs` | Who stands in a moving sector: crushing, fitting, riding a floor |
| `surfaces.rs` | What can move, change or scroll on a map, for the renderer |

Sector light effects are in [`lights.rs`](../../crates/engine/src/lights.rs) and switch textures in
[`switches.rs`](../../crates/engine/src/switches.rs). `SectorMovers` keeps the state of both.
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

### Specials translate into a typed semantic model

A special number means different things in different rule sets. Doom 1.2 lacks 99–141, Boom adds generalized bit-field
specials and numbered extended specials, MBF and MBF21 add more, and Heretic, Hexen, Strife and the UDMF namespaces each
number specials differently. Redlink therefore never dispatches on raw numbers in gameplay code. When `RuntimeLevel` is
built, each line and sector special is translated once into a format-independent model in `crates/engine/src/specials`.
The compatibility profile and its predicates come from [`redlink-definitions`](../../crates/definitions/src/compat.rs).

* `LineSpecial` keeps the raw number for diagnostics. It adds a `Trigger` (walk, switch, manual use, or gun; once or
  repeatable; whether players or monsters may fire it) and a `LineAction`.
* `LineAction` holds a typed action: door, floor, ceiling, platform, stairs, donut, light, teleport, exit or scrolling
  wall. A `DoorAction`, for example, names its target (back sector or the line's tag), kind, speed in units/s, wait in
  seconds, key lock, and what using an active door does. Numbers that the active rules do not define, and Boom's and
  MBF's that Redlink does not run yet, are `Unknown` and have no effect.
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
  comes from the definitions crate's boss death data, not from the special tables.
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
* `has_pass_use_flag`: Boom's line flag 512 passes a use on to the lines behind it.
* `has_texture_definition_lumps`: Boom's `ANIMATED` and `SWITCHES` lumps replace the built-in animated ranges and switch
  pairs; see [Classic scene rendering](classic-rendering.md).

The default is Doom 1.9 in the Vanilla standard. This controls action behavior only: Redlink does not impose original
vanilla map-size limits. The engine's `compatibility_for_map` switches the profile's family to Strife when the decoded
map identifies Strife data. Runtime conversion rejects unsupported encodings, including Hexen binary and UDMF. MBF,
MBF21 and ID24 remain named standards without configured action parameters, so runtime conversion rejects those
profiles.

`ResourceStore::compat_level` chooses the level, once for the whole WAD that holds the map. The base IWAD is Doom 1.9.
For an add-on, its own `COMPLVL` lump decides (`vanilla`, `boom`, `mbf` or `mbf21`; the last two run under Boom rules
with a warning). Without one, any line or sector special that exists only from Boom on, in any of the WAD's maps, gives
Boom, and the log names the first one found. Everything else is Doom 1.9. The player cannot override the choice yet, and
UMAPINFO is not read.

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

Player movement passes every accepted linedef crossing to the specials. All classic walk-over actions run from either
side, except teleports, which need a crossing from the front. Under Doom 1.9 a once-only special clears after the
attempt even if no target was available; under Boom only when something started. A repeatable one stays active. Crossing
never presses a switch texture.

Monsters trigger the few walk-over actions the original allows them: door 4, lifts 10 and 88, and teleports 39, 97, 125
and 126. The last two refuse players. Boom adds more [teleports](#teleports) for them.

Boom's generalized lines run by the same rule, whichever way they are activated, and say themselves whether monsters may
activate them. A monster that walks into a generalized push or switch line it may activate uses it. Doors flagged secret
stay shut to monsters, except classic 4 and 46. Crossing or shooting a locked door without its key grunts and shows the
same message as using it.

## Doors

Implemented door paths:

* **Manual doors** act on the line's back sector: classic 1, 26–28, 31–34, 117 and 118, and Boom generalized doors with
  push triggers. Monsters can open special 1, unless the line is flagged secret.
* **Switch doors** act on every idle sector carrying the line's tag: classic 29, 42, 50, 61, 63, 99, 103, 111–116 and
  133–137, and Boom generalized switch doors. A switch that starts something exchanges its texture, and a repeatable one
  changes back after one second; see [Classic scene rendering](classic-rendering.md).
* **Walk-over and shot doors** act on tagged sectors too: 2–4, 16, 75, 76, 86, 90 and 105–110 by crossing, 46 by a shot.
* **Locked doors** need the card or skull of their colour; see [Keys](#keys).
* **Timed doors** belong to a sector, not a line: sector type 10 closes 30 seconds into the level, and type 14 opens
  after five minutes.

Classic doors travel at 70 units/s, or 280 units/s for blazing doors. They wait 150/35 s; close-then-open doors wait 30
s. Boom generalized doors decode their own speed (2, 4, 8 or 16 units per tic) and delay (1, 4, 9 or 30 s). Opening
doors rise to the lowest ceiling among sectors sharing a two-sided line with them, less 4 units. Reaching past the
target snaps to it, including when the target is below the current ceiling. A snap downwards that would leave an
occupant less than its height of room is undone, and the door carries on as if it had arrived, as the classic mover
does. Close-wait-open doors return to their starting ceiling.

A closing door that would leave a body less than its height of room restores its previous height. Close-only doors then
hold; every other kind reopens. Doors never crush. Using an active manual door does what its source rules say: classic
raise doors reverse, and Boom generalized doors ignore the use. A classic open-and-stay use restarts the active door as
an open-and-stay door, where classic engines start a second, competing mover.

Under Boom rules (`doors_light_tagged_sectors`, Boom's `comp_doorlight`) the tag of a manual door's line selects sectors
to light: at each step they get a light between the darkest and brightest around them, as far as the door is open. This
is MBF's gradual form, `EV_LightTurnOnPartway`, for Boom maps too; Boom itself switches the light when the door arrives.
A tagged sector's own current light counts as one around it, so without a darker neighbor it does not dim again.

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
lower bound unset for these variants. Special 47 starts one when a shot hits its line.

Classic stairs start at tagged sectors and follow front-to-back, two-sided links in map line order while the floor flat
matches the seed sector's flat. Specials 7 and 8 build 8-unit steps at 8.75 units per second. Specials 100 and 127 build
16-unit steps at 140 units per second. Under Doom's rules a busy matching neighbour still adds one step to the height,
and tagged sectors before the last step built start no stairs of their own. Boom has neither defect
(`counts_busy_stairs`, Boom's `comp_stairs`). The renderer prepares the reachable stair chain, including different
branches that can become reachable after a floor transfer.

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

## Linedef lighting

Classic specials 12 and 80 set tagged sectors to the brightest adjacent light. In sector order, the first positive
result also supplies the remaining targets, as in the released source. Special 104 dims targets to the lower of their
current light and their neighbours' light, reading each target's neighbours when it runs. The remaining light settings
are 255 (13, 81, 138) and 35 (35, 79, 139). The switch variants 138 and 139 press their button even if no sector matches
the tag. Special 17 starts a slow strobe in each target without an active mover and clears that sector's special.
Existing animated effects and linedef lighting both write the live sector light.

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
request those routes without clearing the line. The engine retains the first request until the host consumes it. The app
freezes simulation and releases the active map scene as soon as it accepts a campaign exit, then advances the profile's
intermission and mounted-resource map transition. It keeps the final intermission page visible while the next map loads.

## Shot activation

Classic shot activations 24, 46, and 47 run when a hitscan attack reaches their line: one it stops at, or an open one it
passes through. The player's guns, fist and chainsaw trigger all three; monsters' bullets trigger only 46. The switch
texture changes even when no mover can start; under Boom only when something started, except that Boom always presses
46, which Redlink does not. Missiles and splash damage do not activate lines.

## Keys

The player collects any of the six classic card and skull things within pickup reach: their boxes overlap (36 units on
each axis) and the key is at most 8 units below and 56 above the feet, whichever sector it lies in. Classic locked doors
accept either key of the requested colour. The inventory survives teleportation. Keys are taken away on leaving a level,
as in `G_PlayerFinishLevel`. Keys not spawned at the current skill cannot be collected. The game shows the pickup
message, the gold tint and the keys on the status bar; the pickup sound plays.

## Compatibility status

The engine tests named below are in two folders of `crates/engine/src`. `movers/tests/` has one file each for ceilings,
doors, floors and monsters at doors, with the shared rooms in `movers/tests.rs`; `activation/tests/` has one each for
keys, switches, teleports and Boom's triggers. Lights, platforms, elevators and switch textures have their own
`tests.rs`, and so does the decoding in `specials`.

* **Implemented**: height-based classic floor actions triggered by crossing, switch use or a shot. Engine tests cover
  destination and speed, grounded following at three rates, obstruction and retry, switch completion, and classic versus
  Boom sector ownership.

* **Partial**: classic sector light effects (types 1, 2, 3, 4, 8, 12, 13 and 17, and the same effects in Boom
  generalized sector types).
  * Evidence: `crates/engine/src/lights/tests.rs` covers strobe
    timing at three rates, the black fallback, the random start window, the
    glow trace at the classic rate and its bounds at a finer one, flicker
    durations, fire-flicker values and interval, and frame-partition
    independence.
  * Exclusion: the original's exact random sequence.
* **Implemented**: classic linedef lighting over player crossing or switch use, as listed above. Engine tests cover the
  brightness settings, slow strobe and sector special clearing, and a light button with no target.

* **Implemented**: classic platforms. Engine tests cover the lift cycle with a grounded player, stop and resume during
  motion and a wait, and an immediate flat change with the next-higher floor as the destination.
* **Partial**: classic crushers, with the known differences listed under [Crushers](#crushers).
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
  * Every generalized family decodes and runs. `tests/doors.rs`, `tests/floors.rs`, `tests/ceilings.rs` and
    `platform/tests.rs` cover every target, speed and change.
* **Partial**: Boom's numbered line specials.
  * The [action reference](../linedef-action-reference.md#boom-numbered-linedefs) lists the numbers that run.
    `specials/decode/tests.rs` checks their triggers against Boom's reference; `tests/ceilings.rs` and
    `tests/floors.rs` cover the actions Doom lacks.
  * The others, and MBF's 271 and 272, translate to `Unknown`. Translating the Ancient Aliens maps found, for example,
    242, 260, 271 and 272.
* **Partial**: manual, switch-activated, and classic walk-over doors as listed above.
  * Evidence: `tests/doors.rs`, `tests/switches.rs`, `tests/keys.rs` and `tests/monsters.rs` cover target height, cycle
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
* **Unsupported**: Heretic, Hexen, Strife and UDMF special numbering. Their specials translate to `Unknown`.

## Level exits, intermission and finale

The app consumes player exit requests through Doom I and Doom II campaign routes, preserves player resources across
maps, and loads destinations from the already mounted resource stack. IWAD profiles declare whether their campaigns use
episode maps or numbered maps; Freedoom Phase 2 keeps its distinct profile while using the numbered-map layout. The
engine's `Intermission` runs the stats, next location and finale in tics and names the next map; the app draws the page
it shows. The 320×200 composition scales per axis to fill the viewport, including the original 50/320 left and right
margins. Pages use IWAD backgrounds, labels, fonts and number patches.

The stats page counts kills, items and secrets up by 2% a tic and the time and par time by three seconds a tic, pausing
a second before each, as `WI_updateStats` does; Attack or Use shows them in full, and a second press advances. Par times
come from the definitions crate's `par_seconds`. The next-location page also advances after four seconds. In Doom's
first three episodes, the episode map animates behind both pages from the definitions crate's `episode_map` data. The
next-location page splats the finished levels, and the secret level once a secret exit was taken, and blinks the "you
are here" pointer at the level entered.

Use restarts the level for a dead player inside `World::advance`, which tells the app to reset its view. Dying clears
the secret exit, as the original's player rebirth does.

The finale types its story text over a tiled flat at three tics a character, from the definitions crate's `finale_text`
data and the original strings. In Doom the text stands 250 tics once typed, then wipes to the end picture, or after
episode 3 to the bunny scroll and its spelled-out end, as `F_Ticker` and `F_BunnyScroll` do. In Doom II, Attack or Use
after 50 tics moves on; after MAP30 it wipes to the cast call.

The definitions crate's `CAST_CALL` data names each actor class in `castorder`'s order; each walks its `See` states,
attacks after twelve state changes, alternating melee and missile, and dies on Attack or Use, as `F_CastTicker` and
`F_CastResponder` do. The original restarts the cast when Attack or Use is pressed and kills on other keys; Redlink
kills on Attack or Use. Each frame is drawn front on over `BOSSBACK`, mirrored when its lump stores it as another
frame's mirror, with the name beneath.

## Remaining gaps

* Boom's and MBF's numbered specials.
* Boom friction and pushers.

## References and provenance

* Classic triggers, monster permissions, door speeds, waits, key colours and sector types were derived from id
  Software's released Doom source (linuxdoom-1.10, GPL-2.0) by reading its special dispatch functions.
* Doom 1.2 versus 1.666 availability comes from the Unofficial Doom Specs 1.666. Its trigger columns contain known
  errors (for example 105 and 111, and the manual target of 46), so the source was preferred where they disagree.
* Boom generalized bit layouts and parameters come from the prboom-plus sources (GPL-2.0-or-later).

Only facts were used; no code was copied or translated.
