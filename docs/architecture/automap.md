# Automap architecture

The automap is a map-space view of the current level drawn instead of the 3D view. This document records ownership, the
classic behavior it follows and how GPU visibility feeds line mapping.

## Ownership

* `redlink-engine::automap` owns gameplay-relevant automap state:
  * which lines are mapped,
  * the computer area map flag,
  * the map-reveal cheat state,
  * line classification against current sector heights.

  This state belongs with the level and its future save data.
* The engine also owns the automap view (`AutomapView`): zoom, pan, follow mode and the whole-map toggle. It is pure
  map-space math so it can be tested headlessly. The view is expressed in frame heights per map unit and outputs
  normalized device coordinates, so it is independent of resolution.
* Colours are presentation policy. The engine reports semantic `AutomapLineStyle`s; the application maps them to palette
  indices.
* The renderer draws lines it is given and knows nothing about the level.

## Rendering

`redlink-render` draws the map in place of the scene while a `MapView` is set. Lines stay in map coordinates on the GPU,
in two independently uploaded sets: `Level`, re-uploaded only when classification changes, and `Markers` for small
per-frame lines such as the player arrow. The view (centre, scale, line width) is a uniform, so panning and zooming
upload nothing. Each line is one instance that the vertex shader expands into a square-capped quad of constant screen
thickness, at least one pixel wide. Lines, grid and background use the active view palette. Changing the palette
updates a uniform while the line buffers retain their indices. The grid is a
full-screen pass whose fragment shader tests each pixel's map position against the grid, so it costs no CPU work or
uploads. Line width is given in frame heights; the application uses one classic pixel (1/200 of the frame height).

## Classic behavior

Source: id Software's linuxdoom-1.10 `am_map.c` (GPL-2.0). The classifier uses the behavior documented by that source.

| Case | Style | Classic colour |
|---|---|---|
| One-sided line | `Wall` | red (palette 176) |
| Teleporter | `Teleporter` | red range middle (184) |
| Secret flag (0x20) | `Wall`; `Secret` with the cheat | red |
| Floor heights differ | `FloorStep` | brown (64) |
| Only ceiling heights differ | `CeilingStep` | yellow (231) |
| No height change | `Unchanged`, cheat only | grey (96) |
| Unmapped, computer map held | `Unmapped` | grey (99) |
| Never-drawn flag (0x80) | hidden unless cheating | — |
| Things, second cheat stage | `Thing` | green (112) |
| View centre point | `Crosshair` | grey (96) |

* Classification is evaluated against current sector heights, so a closed door reads as a ceiling step and changes as it
  moves.
* Classic Doom colours only special 39 as a teleporter. Redlink colours every special whose semantic family is teleport.
  This is a deliberate, visible deviation.
* View rates are defined per 35 Hz tic and converted to seconds: zoom is 1.02 per tic, pan is 4 pixels per tic over a
  168-pixel frame height, the initial scale is the whole-map scale divided by 0.7, and the closest zoom fits two player
  radii in the frame height. The view centre is kept inside the map bounds.
* The player arrow is the classic seven-segment arrow scaled by `8 * player radius / 7`.
* `IDDT`, typed while the map is open, steps the cheat: every line classified, then things too, then off
  (`AM_Responder`). Each thing is a triangle pointing along its angle, its tip 16 units ahead and its back corners 8
  behind and 11.2 to each side (`AM_drawThings`): the player, every live actor and every map thing still in the level.
  The original keeps the cheat stage from level to level; Redlink starts each level with it off. While cheating, the
  original also swaps the player arrow for one that spells "ddt"; Redlink keeps the plain arrow, since that shape is a
  source table.
* A grey point marks the centre of the view (`AM_drawCrosshair`).
* Opening the map centres it on the player again, keeping the scale, and forgets the whole-map toggle
  (`AM_initVariables`, `AM_ENDKEY`). Zooming does not cancel the toggle, so `0` still restores the earlier view.
* The weapon is not drawn while the map is open.
* Classic Doom draws the map in a 320 by 168 frame and always shows the status bar over the rest, whatever the screen
  size. Following Helion, Redlink fills the window with the map and keeps the HUD of the current screen size over it, so
  the map centre is the window centre.
* The computer area map shows the unmapped lines from the frame it is picked up.
* The grid has 128-unit blocks in palette colour 104, aligned to the origin in the `BLOCKMAP` header as `AM_drawGrid`
  does, or to the lowest vertex less 8 units, where node builders put it, when a map has no `BLOCKMAP`.

## Application controls

After the window's keyboard classifier selects the gameplay-key route, the app offers physical keys to the automap
before forwarding unhandled presses and all releases to the gameplay bindings. While the map is open, the screen-size
keys `=` and `-` reach it as zoom keys, as `M_Responder` leaves them to the map. Menu and global shortcuts are handled
before this route, and an active menu consumes gameplay keys and releases. The automap controller owns its key mapping
and maps styles to the classic `PLAYPAL` indices.

| Key | Action |
|---|---|
| Tab | open or close the map |
| F | toggle follow mode |
| `=` / `-` (or keypad `+` / `-`) | zoom in / out while held |
| `0` | toggle the whole-map view |
| G | toggle the grid |
| M | mark the view centre with the next digit |
| C | clear every mark |
| Arrow keys | pan while follow mode is off |

The game keeps running while the map is open, as in classic Doom. Level lines are reclassified and uploaded when the map
opens and whenever sector plane heights change; only the player arrow is uploaded every frame. The automap also works
while the free-flight camera is selected.

The map closes on the alive-to-dead transition, clearing held pan and zoom keys. This leaves mapping knowledge and marks
intact, and the player can open the map again after death. Level restart continues to reset the map as before.

### Marks

`AutomapMarks` keeps the classic ten slots: each mark takes the next slot in turn, overwriting the oldest, and is drawn
as that slot's `AMMNUM0`–`9` picture with its top-left at the mark, less the picture offsets. Marks start empty with
each level. The application draws them on the virtual screen (see [Screen UI
space](platform-rendering.md#screen-ui-space)). Classic Doom skips a mark whose digit would cross the map frame's edge;
Redlink lets the frame clip it.

### Messages, title and stats

As `AM_Responder` does, the follow, grid, mark and clear keys report "Follow Mode ON" or "OFF", "Grid ON" or "OFF",
"Marked Spot" with the slot's number, and "All Marks Cleared" as game messages. While the map is open, the map's title
shows in the HUD font at the left, its bottom on the status bar's top (`HU_TITLEX`, `HU_TITLEY`). Options > Automap Display > Show
Map Title turns it off. It stands on the top of the HUD shown: the status bar, the fullscreen HUD, or the bottom of the
screen without either.

Options > Automap Display > Show Stats, off by default, shows the level's time in hours, minutes and
seconds, and the monsters killed, items picked up and secrets found out of the totals the intermission uses. They stand
in the top right corner, one line each, under `NOCLIP` and the frame rate when those show.

## Line mapping

Classic Doom marks a line as mapped when its software renderer draws one of its segs. Redlink renders on the GPU, so it
needs another source.

Decision: a GPU visibility pass reports visible surfaces, and the application resolves them to level lines.

* Each scene vertex carries an opaque surface ID. The scene pass writes it to an integer colour target; after depth
  testing only visible surfaces remain.
* A compute pass reduces that target to a bitset of visible IDs, read back asynchronously with a few frames of latency.
* The application decodes the bitset and passes line indices to the automap. Wall IDs map to their line. Floor and
  ceiling IDs map to a subsector, whose seg lines are all marked. This reproduces classic marking of steps seen from
  their upper side, which show no wall pixels.
* The renderer never holds or mutates the mapped state.

Scene, engine, and application implementation:

* `SurfaceOwner` (`crates/render/src/scene/mesh/owner.rs`) records the map element of every scene vertex: the linedef
  for walls and masked middle textures, the subsector for floors, ceilings and sky planes. IDs interleave the two (line
  `i` is `2i`, subsector `i` is `2i + 1`), so the bitset stays about as small as the map.
* `RuntimeLevel` keeps every subsector's seg lines in two flat tables, and the application expands visible subsectors
  through them.
* The application enables sampling whenever a simulated player exists and requests at most one sample per classic tic
  (35 per second), since the classic world and its marking change at most once per tic. It feeds every completed sample
  to `AutomapState::mark_visible_lines` (even while the map is closed) and reclassifies the map's lines only when a line
  was newly mapped.
* A throwaway probe at the Freedoom 2 MAP01 start (Vulkan, debug build) mapped 110 of 1,274 lines from the first sample.
  The mouse was not controlled during the probe. This is not yet compared against the lines classic Doom maps from the
  same view.

Renderer implementation (`crates/render/src/visibility.rs`):

* Sampling is opt-in (`Renderer::set_surface_visibility`) and on request (`Renderer::request_visible_surfaces`). Only
  one readback is in flight. A frame writes surface IDs only when a sample was requested and the previous result has
  been collected, through a second scene pipeline with an `R32Uint` target; other frames use the plain pipeline and pay
  nothing extra.
* The compute pass reads IDs on a grid of at least 240 rows (every fourth pixel each way at 1080p), at least as fine as
  the classic 320x200 screen, and sets each ID's bit with `atomicOr`, reading the word first to avoid contended writes.
  Reading every pixel dominated the pass's cost.
* Measured A/B (release build, Freedoom 2 MAP01 start, Vulkan, Intel UHD Tiger Lake GT1, second 5 s window of three
  alternating runs): the reduction took 0.96–1.63 ms reading every pixel and 0.21–0.28 ms on the grid, against a
  0.21–0.44 ms floor for a shader that reads nothing. From the starting views of MAP01, MAP02 and MAP05 the first sample
  mapped 111, 195 and 15 lines reading every pixel and 110, 195 and 15 on the grid. Making each row run of one surface
  record once did not measurably help.
* `Renderer::take_visible_surfaces` polls the device without blocking and copies the newest bitset into a caller-owned
  buffer.
* Measured A/B with the tic pacing (same setup, alternating runs): samples fell from 400–700 to 175 per 5 s window. On
  the least disturbed windows, the mean frame fell from 2.38–2.52 ms at 397–419 fps to 2.26–2.30 ms at 435–443 fps.
  Background load on the machine made other windows vary several-fold in both builds.

Alternatives considered:

* A CPU front-to-back BSP walk with angular occlusion, like the classic seg clipper. It is faithful and headless, but
  duplicates visibility work the GPU already does and costs CPU time that scales with the map.
* Revealing all lines permanently. It is simple but loses classic exploration behavior.

Known limitations:

* Lines appear on the automap up to a tic plus a frame or two after they become visible.
* Seeing any part of a large subsector marks all of its lines, slightly more than classic marking.
* A sampled frame costs one extra 4-byte write per pixel and a compute pass. Measured with `dev frame-stats` (release
  build, Freedoom 2 MAP01 start, Vulkan, Intel UHD Tiger Lake GT1, vsync off, two runs of two 5 s windows): with
  sampling, mean frame 2.17–2.54 ms and p95 3.57–3.88 ms; with sampling disabled, mean 2.10–2.20 ms and p95 2.73–2.79
  ms. One frame in three was sampled (130–150 per second), so a sampled frame costs roughly 1–1.3 ms here. GPU
  timestamps on the same setup split that cost: the scene pass took 1.82 ms on plain frames and 2.09 ms while writing
  surface IDs (+0.27 ms), and the compute reduction took 1.15–1.18 ms when it read every pixel; it now samples a grid
  and at most once per tic (see the renderer implementation above).
* Classic Doom marks segs its renderer processes even behind masked or transparent texels; Redlink marks only what is
  visible after depth testing and alpha discard.

## Status

| Area | Status |
|---|---|
| Line classification and mapped state | implemented, unit-tested |
| View zoom, pan, follow and whole-map toggle | implemented, unit-tested |
| Player arrow | implemented, unit-tested |
| Line rendering (renderer) | implemented, layout and shader tested |
| Input and application wiring | implemented, not visually verified |
| Grid | implemented, not visually verified |
| Marks | implemented, unit-tested; rendering checked once by screenshot (Freedoom 2 MAP01) |
| Messages, map title and stats | implemented, layout unit-tested; not visually verified |
| `IDDT` and the things display | implemented, unit-tested; not visually verified |
| Computer area map | implemented, unit-tested; not visually verified |
| GPU visible-surface sampling (renderer) | implemented, smoke-tested |
| Line mapping from visible surfaces | implemented, unit-tested and probed; not compared with classic marking |
| Rotate mode, overlay mode | not planned yet |
