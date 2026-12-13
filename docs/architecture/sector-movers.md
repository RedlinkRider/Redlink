# Line specials and sector movers

This document records how Redlink interprets line and sector specials across games and compatibility generations, the
player's use action, and the doors it operates. It covers how sector movers are scheduled, how moving planes reach the
renderer, and what is deliberately left out.

## Decisions

### Fixed-step movers on the world tic

Sector movers advance in whole fixed steps of the classic 35 Hz [world
tic](player-movement.md#world-tic-and-classic-randomness), `SimulationRate::DEFAULT`. Mover behavior is defined in
seconds and map units per second; classic values are converted once at the special-definition boundary (`2 units/tic`
becomes 70 units/s; a 150-tic wait becomes 150/35 s). Tests also run movers at other `SimulationRate` values, from 10 to
1000 Hz, to keep that behavior rate-independent.

For a given rate, results do not depend on frame timing. Elapsed frame time enters a step accumulator that accepts at
most 0.25 s per frame; frame times summing to a step boundary within rounding error reach it. The renderer receives
plane heights interpolated between the last two steps by the accumulator's remainder. The player body keeps its existing
elapsed-time integration; see [Player movement](player-movement.md).

Alternatives considered:

* **A configurable 70 Hz default.** Movers used it until the world tic decision. It halved mover step latency, which
  interpolation already hides, and would have left actors either rounding classic durations or on a second clock.
* **Pure elapsed time like the player.** This needs no interpolation, but the order of discrete events (a door reaching
  a body, a wait expiring) would vary slightly with frame partition. That weakens the reproducibility that later actors,
  saves and Redlink-defined demos will need.

Known limitation: collision reads the latest step while the view shows interpolated heights, up to one step behind.
Mixed timing between the player (elapsed) and movers (fixed) is a transitional state.

Mover steps depend on a small engine-private occupant contract: they query the opening at an occupant's position, use
its standing height for clearance, and can ask it to follow a rising floor. `SectorMovers::advance` adapts the current
player body to that contract. The mover implementation does not need the player's inventory or activation state; monster
occupancy and actor movement remain future work.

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
map size), or rewriting per-sector vertex ranges (adds bookkeeping without removing CPU work). The table also fits later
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
* `LineAction::Door(DoorAction)` is fully typed: target (back sector or the line's tag), kind, speed in units/s, wait in
  seconds, key lock, and what using an active door does. Other actions are `Recognized(ActionFamily)` until they are
  modelled, and numbers the active rules do not define are `Unknown` and have no effect.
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
  special-table differences. Map-specific scripted behavior, such as boss-death tag 666 actions, belongs to future
  game-mission rules.
* **`CompatLevel`**: a named behavior profile. Historical Doom releases (Doom 1.2, 1.666, 1.9, Ultimate Doom, Final
  Doom) are variants of the Vanilla standard; Boom 2.02, MBF, MBF21 and ID24 remain distinct standards. Complevel
  numbers are port-specific aliases, not the identity of a standard.

Behavior that differs between generations is asked of the profile through a named predicate, never by comparing levels
at the call site. Implemented predicates are:

* `has_doom_1666_specials`: 99–141 exist.
* `has_generalized_specials`: Boom bit-field specials exist.
* `zero_tag_selects_untagged_sectors`: classic engines apply a tagged action on a tag-0 line to every untagged sector;
  Boom made such lines inert.
* `shares_sector_mover_slot`: vanilla floor and ceiling movers share a sector slot. Mover ownership and zero-tag
  targeting are separate choices.
* `has_texture_definition_lumps`: Boom's `ANIMATED` and `SWITCHES` lumps replace the built-in animated ranges and switch
  pairs; see [Classic scene rendering](classic-rendering.md).

The default is Doom 1.9 in the Vanilla standard. This controls action behavior only: Redlink does not impose original
vanilla map-size limits. The engine's `compatibility_for_map` switches the profile's family to Strife when the decoded
map identifies Strife data. Runtime conversion rejects unsupported encodings, including Hexen binary and UDMF. MBF,
MBF21 and ID24 remain named standards without configured action parameters, so runtime conversion rejects those
profiles. Choosing a map's level from a `-complevel` option, a `COMPLVL` lump, UMAPINFO or IWAD identification is future
work; none of these is detected yet.

## Use action

`SectorMovers::use_line` traces 64 map units from the body's centre along its yaw. Lines are visited nearest first, with
ties going to the lower index. A line without a special ends the trace when it leaves no opening (one-sided, or a closed
two-sided opening). The first line with any special, known or not, ends the trace whether or not it can be used. Only
use-activated triggers (switch and manual) fire, and only from the line's front side, where the body is strictly right
of start→end. These rules follow classic behavior. A one-shot special is consumed only when its action started
something. Holding the use key does not repeat it. The app binds E and Space.

The activation code separates trigger eligibility, typed effect dispatch, and the feedback applied afterward. The use
path clears a successful one-shot and changes a successful switch texture. Other activation paths can apply their own
feedback rules to the same effect dispatcher.

## Walk-over activation

Player movement dispatches classic tagged door specials from accepted linedef crossings. Either side can activate these
doors. The once-only specials 2, 3, 4, 16, and 108–110 clear after the attempt even if there is no available target. The
repeatable specials 75, 76, 86, 90, and 105–107 stay active. Crossing a door special does not press a switch texture.
Generalized crossing and non-player activation are outside this implementation.

## Doors

Implemented door paths:

* **Manual doors** act on the line's back sector: classic 1, 31, 117 and 118, and Boom generalized doors with push
  triggers.
* **Switch doors** act on every idle sector carrying the line's tag: classic 29, 42, 50, 61, 63, 103 and 111–116, and
  Boom generalized switch doors. A switch that starts something exchanges its texture, and a repeatable one changes back
  after one second; see [Classic scene rendering](classic-rendering.md).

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
multiple of it; at other rates a one-tic duration can be off by up to half a step. Random timing comes from a generator
private to the level's lights, not from a reproduction of the classic random table, so the sequence differs from the
original while the distribution of durations is the same.

## Crushers

Classic crusher specials translate to typed ceiling or floor actions. Ceiling crushers 6, 25, 49, 72, 73, 77 and 141
lower into the sector and either stop or cycle back to their starting height; fast variants move at twice the normal
speed. Floor crushers 55, 56, 65 and 94 raise toward the lowest neighboring ceiling. When a living player or actor is
actually squeezed, crushers apply 10 damage every 8 classic tics. They continue moving past dead occupants, which keep
their identity but no longer block a mover. Ordinary doors and noncrushing planes still stop or reverse when clearance
fails.

The mover's fixed-step clock converts the classic damage interval to elapsed time, so the damage cadence remains stable
when render-frame timing changes.

## Floor movement

Classic special 58 raises each idle tagged floor by 24 map units at 35 units per second. The floor uses the same fixed
steps and render height table as doors. A successful step carries a body standing on the effective floor, including
where the body overlaps a portal. A step that would leave less than standing clearance is undone. Classic profiles share
a mover slot per sector. Boom and later profiles allow a floor and door to own separate planes.

Height-based floor actions also raise to the lowest adjoining ceiling (capped by the sector ceiling), raise to the next
higher floor, lower to the lowest or highest adjoining floor, or raise by a fixed offset. Turbo moves travel at 140
units per second. Turbo lowering adds 8 units to a different destination height. A lower-to-highest action with no
adjacent sector has no target in Redlink. The source's fixed sentinel is outside this model.

Specials 30 and 96 raise by the shortest lower texture height found on either side of an adjoining two-sided line. Level
construction caches this height from texture definitions without composing pixels. A missing lower texture uses classic
texture index zero. If no height is available, no floor starts. Redlink avoids the original fixed-point sentinel in that
case.

Floor specials 59 and 93 copy the triggering front sector's floor flat and sector special when the floor starts.
Specials 37 and 84 record the first neighbour at the lowest destination height when the floor starts and apply its flat
and special on completion. The engine owns the live floor flat. Replacement flats appear in the renderer’s mutable floor
batches. A replacement sky material selects sky projection for that floor.

## Classic platforms

The first platform slice implements `DownWaitUpStay`, blazing `DownWaitUpStay`, perpetual raise, and stop/resume:

| Action | Specials | Trigger |
|---|---|---|
| Down, wait, return and stay | 10, 21, 62, 88 | `10` walk once; `21` switch once; `62` switch repeat; `88` walk repeat |
| Blazing down, wait, return and stay | 120–123 | `121` walk once; `122` switch once; `123` switch repeat; `120` walk repeat |
| Perpetual raise | 53, 87 | `53` walk once; `87` walk repeat |
| Stop platforms | 54, 89 | `54` walk once; `89` walk repeat |

These actions select sectors by line tag. A down-wait-up platform descends to the lowest surrounding floor, clamped to
its current height, waits three seconds, returns to its starting height and finishes. Its normal speed is 140 map units
per second; the blazing form travels at 280. Perpetual platforms travel at 35 units per second between the lowest and
highest surrounding floors, with each bound clamped to the current height. They start in a deterministic private random
direction, wait three seconds at each endpoint, and continue until stopped. Their initial direction sequence is not
Doom's random table.

Rising platforms do not crush: an obstructed upward step reverses downward; a blocked downward step retries. A final
step that cannot maintain body clearance is rolled back but still counts as arrival, following the classic plane mover.
Platforms carry a body standing on the moving floor. The stop actions preserve the current phase, including a remaining
wait. A perpetual raise action first resumes stopped platforms with its tag, then starts movers in any other idle tagged
sectors. Classic sectors share one owner slot across doors, floors and platforms; Boom profiles allow a door and
floor-plane mover to run together. Busy sectors are skipped.

One-shot crossing platforms consume their line after the crossing attempt. A switch platform changes its texture only
when it started a mover; a repeatable switch returns after one second. The renderer includes platform target sectors in
movable-sector geometry so zero-height spans needed during motion are present before a platform starts.

Raise-and-copy platforms 14, 15, 20, 22, 66–68 and 95 copy the front flat when they start. The next-higher-floor
variants also clear the target sector special. These platforms rise at 17.5 units per second and finish on arrival. If
blocked, they can descend to their starting floor and retry after one simulation step. The original source leaves the
lower bound unset for these variants. Special 47 runs when the host supplies a hitscan impact.

Classic stairs start at tagged sectors and follow front-to-back, two-sided links in map line order while the floor flat
matches the seed sector's flat. Specials 7 and 8 build 8-unit steps at 8.75 units per second. Specials 100 and 127 build
16-unit steps at 140 units per second. Occupied matching neighbours still contribute one step to the destination height.
The renderer prepares the reachable stair chain, including different branches that can become reachable after a floor
transfer.

Classic donut special 9 uses the tagged hole's first boundary to find the ring, then the ring's first outward-facing
opening to find the model sector. The ring rises and the hole lowers to the model floor at 17.5 units per second. The
ring takes the model flat and clears its sector special on arrival. Both floor slots must be free. Invalid boundaries or
a busy ring leave both sectors untouched.

## Linedef lighting

Classic specials 12 and 80 set tagged sectors to the brightest adjacent light. In sector order, the first positive
result also supplies the remaining targets, as in the released source. Special 104 dims targets to the lower of their
current light and their neighbours' light, reading each target's neighbours when it runs. The remaining light settings
are 255 (13, 81, 138) and 35 (35, 79, 139). The switch variants 138 and 139 press their button even if no sector matches
the tag. Special 17 starts a slow strobe in each target without an active mover and clears that sector's special.
Existing animated effects and linedef lighting both write the live sector light.

Classic ceiling specials 41 and 43 lower to the floor. Specials 44 and 72 stop eight units above it and slow to one
eighth speed on an obstructed descending step. These four actions leave occupants unharmed. Stops 57 and 74 suspend
matching ceiling movers and preserve their slot. Special 40 first starts a raise to the highest neighbouring ceiling,
then tries to lower the floor. The shared classic slot admits the ceiling only, while a profile with separate slots can
admit both.

Player teleports 39 and 97 look up classic type-14 destinations by tagged sector in map order, then by thing order
within that sector. A successful front-side crossing places the player at the destination, sets yaw, resets momentum,
and holds movement and turning for 18 classic tics. The movement update drops its remaining displacement. Special 39
clears after the crossing attempt, including a backside crossing or an absent destination. Redlink rejects destinations
that cannot fit a player and skips destination things not spawned at the current skill. Fog, sound, telefragging and
monster activation remain unsupported.

Classic exits 11 and 51 request the normal and secret routes on switch use and consume the switch. Walk exits 52 and 124
request those routes without clearing the line. The engine retains the first request until the host consumes it. The app
freezes simulation and releases the active map scene as soon as it accepts a campaign exit, then advances the profile's
intermission and mounted-resource map transition. It keeps the final intermission page visible while the next map loads.

Classic shot activations 24, 46, and 47 accept an impacted line from a hitscan caller. Special 46 also accepts monster
attacks. Switch feedback runs even when no mover can start. The engine entry point runs all three effects, while live
weapon input and hitscan tracing are pending.

The six classic card and skull thing types can be collected by a player in the same sector and within pickup reach.
Classic locked doors accept either key of the requested colour. The inventory survives teleportation. Keys are taken
away on leaving a level, as in `G_PlayerFinishLevel`. Keys not spawned at the current skill cannot be collected. Pickup
sprites, sounds and HUD feedback are pending.

## Compatibility status

* **Implemented**: height-based classic floor actions triggered by player crossing or switch use. Engine tests cover
  destination and speed, grounded following at three rates, obstruction and retry, switch completion, and classic versus
  Boom sector ownership. Special 24 runs through the engine impact entry point and awaits weapon tracing.

* **Partial**: classic sector light effects (types 1, 2, 3, 4, 8, 12, 13 and 17, and the same effects in Boom
  generalized sector types).
  * Evidence: `crates/engine/src/specials/light/tests.rs` covers strobe
    timing at three rates, the black fallback, the random start window, the
    glow trace at the classic rate and its bounds at a finer one, flicker
    durations, fire-flicker values and interval, and frame-partition
    independence.
  * Exclusion: the original's exact random sequence.
* **Implemented**: classic linedef lighting over player crossing or switch use, as listed above. Engine tests cover the
  brightness settings, slow strobe and sector special clearing, and a light button with no target.

* **Partial**: classic platforms. Engine tests cover the lift cycle with a grounded player, stop and resume during
  motion and a wait, and an immediate flat change with the next-higher floor as the destination. Weapon tracing and
  platform sounds remain unsupported.
* **Partial**: classic Doom line-special translation (1–141) and sector types (1–17) under the Doom family.
  * Evidence: `specials/tests/decode.rs` checks that every classic number
    except the unused 78 and 85 is defined; that Doom 1.2 lacks 99–141;
    triggers and monster permissions against the released source; door
    targets, speeds, waits and every key colour; and sector effects.
  * Measured (not committed) by translating every map of DOOM1.WAD
    (contributor-supplied shareware) and Freedoom 0.13 `freedoom2.wad`: 427 and
    3,256 special lines, with zero unknown line specials and zero unrecognized
    sector specials. Every map's scene built with the movable-sector set.
  * Other effects range from typed and active to recognized by family. See
    the [action inventory](../linedef-action-reference.md) for the current boundary.
* **Partial**: Boom generalized line specials (0x2F80–0x7FFF) and generalized sector bits.
  * Generalized doors and locked doors decode completely. Other generalized
    families decode their trigger and monster permission only.
  * Boom's and MBF's numbered extended specials (85 and 142 onwards) are not
    tabulated and translate to `Unknown`. Translating the Ancient Aliens maps
    found them, for example 242, 260, 271 and 272, as its only unknown line
    specials.
* **Partial**: manual, switch-activated, and classic walk-over doors as listed above.
  * Evidence: `crates/engine/src/specials/tests.rs` covers target height,
    cycle timing at three rates, frame-partition independence, reopening on
    an occupant, an undone downward snap onto an occupant, passage, reach, blocking, back-side use, reverse and ignore
    reuse, consumption, blazing speed, tagged switches, busy targets, the
    vanilla and Boom zero-tag difference, decoded generalized parameters and
    close-wait-open doors. Scene tests cover spans that exist only for movers,
    live pegging and collapse limits.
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
  * Exclusions: sounds, monster activation, weapon-driven shot triggers, generalized
    crossing, and timed sector doors.
  * Visual door motion has not been verified against a rendered oracle. The
    shader is validated by naga, and the app was confirmed to start E1M1
    without wgpu validation errors.
* **Unsupported**: Heretic, Hexen, Strife and UDMF special numbering. Their specials translate to `Unknown`.

## Outstanding gameplay integration

Partial radiation suit leakage currently uses a deterministic one-in-51 approximation; matching Doom's random stream
awaits shared gameplay RNG. Classic monsters are spawned as dynamic actors with health and collision bodies, but monster
AI, movement, attacks, and state transitions are not implemented. Monster activation remains unavailable. Weapon tracing
needs to call the existing impact entry point. The app consumes player exit requests through Doom I and Doom II campaign
routes, preserves player resources across maps, and loads destinations from the already mounted resource stack. IWAD
profiles declare whether their campaigns use episode maps or numbered maps; Freedoom Phase 2 keeps its distinct profile
while using the numbered-map layout. The engine's `Intermission` runs the stats, next location and finale in tics and
names the next map; the app draws the page it shows. The 320×200 composition scales per axis
to fill the viewport, including the original 50/320 left and right margins. Pages use IWAD backdrops, labels, fonts and
number patches. The stats page counts kills, items and secrets up by 2% a tic and the time and par time by three seconds
a tic, pausing a second before each, as `WI_updateStats` does; Attack or Use shows them in full, and a second press
advances. Par times come from the definitions crate's `par_seconds`. The next-location page also advances after four
seconds. In Doom's first three episodes, the episode map animates behind both pages from the definitions crate's
`episode_map` data, and the next-location page splats the finished levels, the secret level once a secret exit was
taken, and blinks the "you are here" pointer at the level entered. Use restarts the level for a dead player inside the
engine's `step_player`, which tells the app to reset its view. Dying clears the secret exit, as the original's
player rebirth does. The finale types its story text over a tiled flat at three tics a character, from the definitions
crate's `finale_text` data and the original strings. In Doom the text stands 250 tics once typed, then wipes to the end
picture, or after episode 3 to the bunny scroll and its spelled-out end, as `F_Ticker` and `F_BunnyScroll` do. In Doom
II, Attack or Use after 50 tics moves on; after MAP30 it wipes to the cast call. The definitions crate's `CAST_CALL`
data names each actor class in `castorder`'s order; each walks its `See` states, attacks after twelve state changes,
alternating melee and missile, and dies on Attack or Use, as `F_CastTicker` and `F_CastResponder` do. The original
restarts the cast when Attack or Use is pressed and kills on other keys; Redlink kills on Attack or Use. Each frame is
drawn front on over `BOSSBACK`, mirrored when its lump stores it as another frame's mirror, with the name beneath. Boom and MBF numbered additions,
generalized mover families, and sound effects remain outside the classic slice.

## References and provenance

* Classic triggers, monster permissions, door speeds, waits, key colours and sector types were derived from id
  Software's released Doom source (linuxdoom-1.10, GPL-2.0) by reading its special dispatch functions.
* Doom 1.2 versus 1.666 availability comes from the Unofficial Doom Specs 1.666. Its trigger columns contain known
  errors (for example 105 and 111, and the manual target of 46), so the source was preferred where they disagree.
* Boom generalized bit layouts and parameters come from the prboom-plus sources (GPL-2.0-or-later).

Only facts were used; no code was copied or translated.
