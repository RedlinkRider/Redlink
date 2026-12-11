# Command-line architecture

This document establishes the initial command-line design for Redlink. The interface should be familiar to Doom players
without making historical argument parsing conventions part of the engine architecture.

## Decision

The `redlink` executable uses `clap` for typed argument parsing, generated help and input validation. `clap` is used
under its MIT license option. Its default features are disabled; Redlink enables only the features required for derives,
help, usage and useful parse errors.

Command-line parsing belongs to the application boundary. Parser-owned values are converted into a Redlink-owned launch
request before engine initialization. Engine, resource and rendering crates must not depend on `clap` or inspect process
arguments.

The current command-line dependency direction is:

```text
redlink application
        |
        v
redlink-resources
        |
        v
   crustywad
```

The application may coordinate resource mounting and present resource diagnostics. Resource and parser crates must not
depend on the application or own command-line presentation policy.

Redlink uses conventional long options such as `--iwad` as the canonical spelling. A small compatibility layer
normalizes recognized, established Doom spellings such as `-iwad`, `-file`, `-warp` and `-skill`. Unknown options remain
errors. This provides familiar launch commands without copying another port's parser or accepting an unbounded
compatibility language.

## Initial option surface

The initial parser reserves these launch concepts:

* base data selection with `--iwad`;
* ordered add-on loading with `--file`;
* initial map and skill selection with `--warp` and `--skill`;
* configuration and save locations with `--config` and `--save-dir`;
* audio controls with `--no-sound` and `--no-music`;
* diagnostic verbosity with `--verbose`;
* DeHackEd input with `--deh`;
* response files with `--response`;
* demo recording and playback with `--record` and `--play-demo`;
* save loading with `--load-game`;
* gameplay modifiers with `--no-monsters`, `--respawn` and `--fast`; and
* renderer selection with `--renderer`.

Without `--warp` or `--skill`, the game opens at the title screen, as the original does; either one starts a game at
once. `redlink dev frame-stats` also starts a game, since it measures a map.

`--skill` selects the classic Doom skill number when loading the initial map. The New Game menu offers the five classic
labels and restarts the current map at the chosen skill. Current gameplay applies easy, medium, and hard map-thing spawn
flags to supported static things, pickups, and monsters. `--no-monsters` suppresses classic monster actors and remains
active across new-game restarts and campaign map transitions.

`--renderer` selects the native wgpu backend. It accepts `auto` (the default, which honors `WGPU_BACKEND`), `vulkan`,
`gl`, `dx12` or `metal`. Explicit selection restricts adapter discovery to that backend; the chosen window surface must
still support it.

### Developer switches and tools

Builds with the default `devtools` feature add developer switches, named `--dev-*`, and the developer tools of
`redlink-devtools` under one `dev` subcommand. A build with `--no-default-features` has neither. The game options and
the `--dev-*` switches work both before and after `dev`, as in `redlink -iwad DOOM2.WAD dev map-geometry` and
`redlink dev map-geometry -iwad DOOM2.WAD`; the tools exist only after `dev`.

The `--dev-free-flight` switch starts with the free-flight camera instead of player collision.

The `--dev-double-escape-quits` switch makes a second Escape press while the Doom menu is open close the
game. By default, Escape closes the menu and resumes play.

The `--dev-loading-screen-min-seconds` switch sets a minimum display time for successful native loads.
The WAD loader still runs while the screen is visible; if loading finishes sooner, Redlink keeps rendering the loading
screen until the requested time elapses. Its default is `0`, which adds no delay. For example, use
`--dev-loading-screen-min-seconds 2` to keep each short load visible for at least two seconds.

The `--dev-gpu-culling` switch culls scene clusters in a compute pass and draws them indirectly instead
of culling them on the CPU. Where the device lacks compute shaders or indirect execution, Redlink warns and culls on the
CPU. With `dev frame-stats`, the culling line then reports `GPU in N of M frames`, the clusters tested and the draws
recorded; which clusters were drawn is known only to the GPU. See [Visibility and
culling](visibility.md#measured-occlusion) for its measured cost.

The `--dev-gpu-occlusion` switch also culls scene clusters hidden behind depth already drawn. The scene
is drawn in two passes: the first draws the clusters visible last frame, its depth is reduced to hierarchical depth (mip
levels holding the farthest depth of the area each texel covers), and the second draws the clusters in view that this
depth does not hide and the first pass did not draw. It needs indirect draw counts and otherwise falls back like
`--dev-gpu-culling`. It is slower than CPU culling so far; see the TODO.

`redlink dev map-geometry` requires `--iwad`. It builds the selected map scene, prints subsector and plane-generation
diagnostics on standard output, and exits before player-body spawning, loading-screen artwork, colormap/material upload
preparation, UI asset loading, or initializing winit and a wgpu surface. It uses the same decoded map, texture and flat
catalogs, runtime level and scene-builder options as normal startup. Runtime level construction still requires a
player-one start record in the map, even though the tool does not spawn the player body. Use it to iterate on map planes
headlessly:

```sh
cargo run -p redlink -- dev map-geometry -iwad DOOM1.WAD
```

Diagnostics go to standard error. The default level is WARN. Use `--verbose` for INFO, twice for DEBUG, or three times
for TRACE. DEBUG includes the base IWAD identification result, including unknown and ambiguous matches. Normal startup
requires a base IWAD recognized by a supported adapter. `redlink dev iwad` can inspect a readable WAD even when startup
would reject it. It reports the detected profile on standard output and can be combined with verbosity flags.

`redlink dev actor-sim TICS` requires `--iwad`. It builds the selected map's runtime level at the
selected skill, runs that many world tics with player one standing still at its start, and prints one tab-separated row
per actor: class, spawn position, first and last state, state changes, distance moved, final distance to the player, and
the tics it woke and was removed, if any. Compare its output before and after a change to monster behavior; columns are
added as behaviors are implemented:

```sh
cargo run -p redlink -- dev actor-sim 1050 -iwad DOOM1.WAD -skill 4
```

`redlink dev gpu` needs no IWAD. It lists the graphics adapters wgpu finds for the compiled
backends (honoring `WGPU_BACKEND`) with their backend, device type, driver and PCI identifiers, names the adapter
automatic selection picks, and exits without opening a window:

```sh
cargo run -p redlink -- dev gpu
WGPU_BACKEND=gl cargo run -p redlink -- dev gpu
```

A window surface can narrow the choice, so the running game also logs the adapter it selected at info level.

`redlink dev snapshot OUT.png --at X,Y[,Z]` draws one view of the selected map to a PNG file without opening a window
and exits. It draws the world only, with no HUD, weapon or things. Without Z the eye stands 41 units above the floor
under the point. `--at` also accepts the `IDMYPOS` message pasted whole, which gives the angle too. `--angle` faces
counterclockwise from east in degrees, `--pitch` looks up (negative looks down), `--size` defaults to `1280x720` and
`--fov` sets the field of view of a 4:3 view, as the options menu does. Without a hardware adapter, it draws with a
software one.

`--tics N`, `--cross LINE` and `--use LINE` run first, in the order given, and may repeat. The player stands at the
map's start. `--tics` advances the level clock by N tics, `--cross LINE` crosses the line from its front side, and
`--use LINE` uses it from the front, both through the engine's own line activation. LINE is a linedef index. A value
that starts with a minus needs the `--at=-32,635` form:

```sh
cargo run -p redlink -- dev snapshot e1m1.png -iwad DOOM1.WAD -warp 1 1 --at 1056,-3616 --angle 90
cargo run -p redlink -- dev snapshot same.png -iwad DOOM1.WAD -warp 1 1 \
    --at 'ang=0x40000000;x,y=(0x4200000,0xf1e00000)'
cargo run -p redlink -- dev snapshot after.png -iwad DOOM1.WAD -warp 1 1 --at 1056,-3616 --use 12 --tics 70
```

`redlink dev frame-stats` runs the game normally with vsync off. Once the scene is uploaded it prints
the CPU time of each startup phase (mounting WADs, decoding the map, building the level, decoding textures and flats,
building the scene, preparing assets, creating the window and renderer, and uploading the scene, which excludes the GPU
finishing the copy) and the scene's vertex, triangle, batch and material counts. It then prints, every five seconds, the
frame count and rate, mean, p50, p95, p99 and maximum frame times, the surface size, the heading the view faced at the
end of the interval (a map angle in degrees), and how many frames sampled visible surfaces. The startup line names the
graphics adapter.

With `--turn` the view also turns 45 degrees after each summary, so eight intervals after the first face
every direction once from the same position. Interval *n* then covers the view turned *n* − 1 times. The turn is
gameplay look input, which is dropped while a menu is open or when mouse capture changes; check that the headings
advance by 45 degrees.

The window cannot be resized in this mode. A compositor may otherwise maximize it shortly after it opens, which silently
mixed 1600x900 and 1920x1080 runs and changed every pixel-bound pass. A summary whose surface changed during its
interval says so. Compare runs only at equal surface sizes and discard the first interval, which includes warm-up. GPU
pass times are the steadiest figures. Frame time is measured between iterations of the main loop on the CPU and includes
waiting for the GPU. Where the device supports timestamp queries, a second line gives the mean GPU time per pass over
the frames it timed: the scene or automap pass (separately for frames that wrote surface IDs), the visibility reduction
and the virtual-screen pass. The GL backend reports GPU timing as unsupported, because its timestamps were observed
running backwards between passes. A third line gives the mean scene culling work per frame that drew the scene: clusters
kept of those tested, draw calls, the share of scene indices drawn, and the CPU time spent culling and recording the
scene's draws. A fourth line reports an occlusion probe of the interval's view: once per interval, the clusters that
passed frustum culling are drawn again depth-only against the finished depth buffer, each in its own occlusion query,
and the line gives how many had a visible sample and what share of their indices was hidden. It bounds what occlusion
culling at cluster granularity could reject. The probing frame draws those clusters twice, which this frame's time
includes. Some surfaces cannot present without waiting for the display refresh, among them wgpu's GL backend outside
Windows; the option then warns that frame times may be capped at the refresh rate. With Mesa GL, `vblank_mode=0` lifts
the cap. Results are measurements of one system and scene, not benchmarks:

```sh
cargo run --release -p redlink -- dev frame-stats -iwad DOOM1.WAD
```

The `dev map-geometry` report is an integrity report, not a visual-correctness score. It records closed seg chains,
bounded and rejected BSP cells, and convex polygons accepted for fan triangulation. It deliberately does not report a
“rendered subsector” total: emitting triangles does not establish correct sector coverage, absence of void slabs, or
correct appearance from a player view. Geometry changes must still be checked against rendered views, such as
`dev snapshot`, or image-based regression fixtures.

`--iwad`, ordered `--file` mounts, `--warp`, `--skill`, `--no-monsters`, and `--renderer` are active. `--warp` accepts
an `E#M#` or `MAP##` name, a commercial-style numeric map, or separate episode and map numbers. With `--skill` alone,
Redlink prefers `E1M1` when present and otherwise selects `MAP01`. The shareware IWAD refuses `--file`, as the original
does. Other reserved options are currently placeholders.
Supplying one must produce an explicit diagnostic rather than silently pretending that its behavior exists. Each option
should be activated only with the subsystem implementation and tests that establish its semantics.

Ordered resource arguments must retain user-supplied order because later mounts can override earlier mounts. Paths are
represented with `PathBuf`; they must not be forced through UTF-8 conversion.

## Compatibility guidance

The common `-iwad`, `-file`, `-warp` and `-skill` vocabulary is documented and used across established ports including
Chocolate Doom, DSDA-Doom and the ZDoom family. Redlink follows those recognizable concepts, but its internal types and
validation remain independently designed.

Do not introduce GZDoom-style `+command` processing until a real console or configuration-variable system defines its
ownership and semantics. Do not silently ignore unknown arguments. Response-file expansion, IWAD search paths and
automatic game detection require separate designs because they involve filesystem policy rather than only syntax.

## Alternatives considered

Hand-written parsing would make single-dash compatibility easy, but would duplicate help generation, validation and
error reporting. It is rejected.

Exposing only historical single-dash options would preserve familiar spelling at the cost of surprising modern CLI
behavior. Redlink instead documents double-dash options and accepts a finite set of legacy aliases.

Adding a `run` subcommand would organize future tooling, but it diverges from the direct launch shape expected of Doom
source ports. The game executable therefore has no required subcommand. Developer tools share one `dev` subcommand,
which sits right after `redlink` as `commit` does in `git commit`, so a tool's name never hides at the end of a long
launch line.
