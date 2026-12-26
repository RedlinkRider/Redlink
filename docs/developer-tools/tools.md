# Developer tools

Builds with the default `devtools` feature add developer switches, named `--dev-*`, and the
developer tools of `redlink-devtools` under one `dev` subcommand. A build with
`--no-default-features` has neither. The game options and the `--dev-*` switches work both before
and after `dev`, as in `redlink -iwad DOOM2.WAD dev map-geometry` and `redlink dev map-geometry
-iwad DOOM2.WAD`; the tools exist only after `dev`.

`redlink dev map-geometry` requires `--iwad`. It builds the selected map scene, prints subsector and
plane-generation diagnostics on standard output, and exits before player-body spawning,
loading-screen artwork, colormap/material upload preparation, UI asset loading, or initializing
winit and a wgpu surface. It uses the same decoded map, texture and flat catalogs, runtime level and
scene-builder options as normal startup. Runtime level construction still requires a player-one
start record in the map, even though the tool does not spawn the player body. Use it to iterate on
map planes headlessly:

```sh
cargo run -p redlink -- dev map-geometry -iwad DOOM1.WAD
```

With `--audit` it checks instead that the scene has every floor, ceiling and wall, on the map `-warp`
selects or on every map of the mounted WADs:

```sh
cargo run --release -p redlink -- dev map-geometry --audit -iwad freedoom1.wad
```

Each missing or incomplete surface has a tab-separated row: the map, the subsector or line side, the
part, the reason, the area in square map units, and a spot to look at, for walls with its height. The
last line gives the totals. The command fails if a surface is `unexplained` or a map can't be loaded.

For floors and ceilings it works out the area of each subsector from the map's nodes and lines, and
subtracts the triangles of the finished scene. These reasons are fine:

* `no area`: the nodes leave the subsector less than half a unit of width.
* `outside the map`: all of it lies behind one-sided walls.
* `covered by others`: the planes of other subsectors cover all of it, as where a node builder's
  rounding puts a short seg on the wrong side of a partition. Look at a large one with
  `dev snapshot`; the audit doesn't compare heights or flats.
* `unreachable`: no node leads to it, so the original doesn't draw it either.
* `no flat`: its sector names no flat there, only `-`. The original stops with an error on such a
  map.

For walls it works out which lower, middle and upper parts the original draws on each line side that
has segs, and subtracts the triangles that face that side. Next to a sector that can move, it also
opens each part, and marks one that is missing only then `once moved`. A sector with deep water has
the heights of its control sector, as seen from between the control's floor and ceiling. One reason
is fine:

* `no texture`: the side has no texture there, or an undefined one, and the scene shows no
  neighbouring flat in its place.

The audit doesn't check which texture a wall shows, the sky above walls, or what the graphics card
draws.

`redlink dev iwad` requires `--iwad` and reads nothing else. It prints the game Redlink recognizes
in that WAD and its lumps in order, tab-separated: index, namespace, name as Redlink looks it up,
name as written in the WAD, and size in bytes.

`redlink dev specials` requires `--iwad`. It lists the line specials of the map `-warp` selects, or
of every map of the mounted WADs: how many lines have each number, and the trigger and action
Redlink gives it under that map's compatibility level. `Unknown` marks a number that does nothing.

With `--special N`, or several as `--special 252,253`, it lists each line with one of these numbers
instead: its index, tag, ends, length, sectors in front and behind, and the texture offsets and
textures of its front side. The sectors its tag selects follow, with their heights, light, special
and flats, and the spot with the most room for a player to stand on, or `-` if there is none. Use
the line index for `snapshot --use` or `--cross`, and the spot for `world-sim --at` or
`snapshot --at`. The output is tab-separated. The command builds no scene and opens no window. Use a
release build, as large maps take minutes to load in a debug build:

```sh
cargo run --release -p redlink -- dev specials -iwad DOOM2.WAD -file PWAD.wad
cargo run --release -p redlink -- dev specials -iwad DOOM2.WAD -file PWAD.wad -warp 1 --special 223,253
```

`redlink dev actor-sim TICS` requires `--iwad`. It builds the selected map's runtime level at the
selected skill, runs that many world tics with player one standing still at its start, and prints
one tab-separated row per actor: class, spawn position, first and last state, state changes,
distance moved, final distance to the player, and the tics it woke and was removed, if any. Compare
its output before and after a change to monster behavior; columns are added as behaviors are
implemented:

```sh
cargo run -p redlink -- dev actor-sim 1050 -iwad DOOM1.WAD -skill 4
```

With `--fire` player one holds fire throughout, as the game's step does, so its shots alert monsters
that can hear them. `--at X,Y` starts player one there instead, and takes the `IDMYPOS` message or
the free-flight camera's line as pasted, so a fight seen in the game can be rerun. With `--god`
player one plays in god mode; without it a large fight soon kills it, and the monsters stop
attacking. The report counts the missiles in flight: the peak, and summed over the tics with their
mean. Time a run to measure the simulation's cost; use a map with at least 200 monsters, as
smaller ones hide it.

`redlink dev world-sim TICS` runs one selected map through the same world tic as the game.
It advances player movement and combat, line specials, sector movers, lights, and actors.
It requires `--iwad` and accepts the usual map, add-on, and skill options. The command
loads the runtime level without building a render scene or opening a window.

```sh
cargo run -p redlink -- dev world-sim 140 -iwad DOOM1.WAD -warp 1 1 --forward 1 --fire
```

`--forward` and `--strafe` hold movement at a value from −1 to 1. Positive values move
forward or right. `--turn` applies a yaw change in degrees each tic. `--use` presses use
on the first tic, and `--fire` holds attack throughout. `--at X,Y` uses the same starting
position format as `actor-sim`. `--god` enables god mode.

The tab-separated report summarizes the player, sector changes, and actors. If the
player reaches an exit, the tool reports it and stops on that tic.

`redlink dev gpu` needs no IWAD. It lists the graphics adapters wgpu finds for the compiled backends
(honoring `WGPU_BACKEND`) with their backend, device type, driver and PCI identifiers, names the
adapter automatic selection picks, and exits without opening a window:

```sh
cargo run -p redlink -- dev gpu
WGPU_BACKEND=gl cargo run -p redlink -- dev gpu
```

A window surface can narrow the choice, so the running game also logs the adapter it selected at
info level.

`redlink dev snapshot OUT.png --at X,Y[,Z]` draws one view of the selected map to a PNG file without
opening a window and exits. It draws map geometry, things, and actors. Without Z the
eye stands 41 units above the floor under the point. `--at` also accepts the `IDMYPOS` message
or the free-flight camera's `x,y,z=(X,Y,Z) ang=DEGREES` line pasted whole, which give the angle
too; the free-flight line also gives the height. `--angle` faces counterclockwise from east in
degrees, `--pitch` looks up (negative looks down), `--size` defaults to `1280x720` and `--fov` sets
the field of view of a 4:3 view, as the options menu does. Without a hardware adapter, it draws with
a software one.

`--tics N`, `--cross LINE` and `--use LINE` run first, in the order given, and may repeat. The
player stands at the map's start. `--tics` advances the level clock by N tics, `--cross LINE`
crosses the line from its front side, and `--use LINE` uses it from the front, both through the
engine's own line activation. LINE is a linedef index. The snapshot shows sector heights and
sprite positions at the final tic. A value that starts with a minus needs the
`--at=-32,635` form:

```sh
cargo run -p redlink -- dev snapshot e1m1.png -iwad DOOM1.WAD -warp 1 1 --at 1056,-3616 --angle 90
cargo run -p redlink -- dev snapshot same.png -iwad DOOM1.WAD -warp 1 1 \
    --at 'ang=0x40000000;x,y=(0x4200000,0xf1e00000)'
cargo run -p redlink -- dev snapshot after.png -iwad DOOM1.WAD -warp 1 1 \
    --at 1056,-3616 --use 12 --tics 70
```

For per-view regression images, save a reference PNG and record the WADs, map, viewpoint,
steps, image size, field of view, and graphics backend. Repeat the same command with a
new output path and `--against REFERENCE.png`. Redlink saves the new image and fails if
the dimensions or any decoded RGBA pixels differ. Use the same backend and driver when
checking exact pixels. Reference images shared with the project should use redistributable assets.

```sh
cargo run -p redlink -- dev snapshot actual.png -iwad freedoom2.wad -warp 1 \
    --at 1440,256 --angle 90 --size 640x360 --renderer vulkan --against reference.png
```

`redlink dev view-coverage` reports uncovered pixels: those of the world view that no wall, flat or
sky of the map covers. It renders sample views without opening a window and without things, then
exits. With `-warp` it checks the selected map, otherwise every map of the mounted WADs, including
IWAD maps that a PWAD does not replace. Maps are rendered in their initial state, with doors closed.

`--views` sets the number of views per map (32). The first is from player one's start; the others
are from thing positions distributed over the map, in varying directions. Half of them are level and
the rest are pitched 30 degrees up or down. Positions outside the map or without room to stand are
skipped, so small maps may have fewer views. `--size` sets the view size (`640x360`).

The output is tab-separated, with one row per view that has at least `--min-pixels` uncovered pixels
(10). Each row gives the map, the pixel count, the position and the pitch. The rows of a map are in
descending order of the pixel count. A map that cannot be rendered has a row with the error, and the
last line gives the totals. To inspect a view, pass its position to `redlink dev snapshot --at`.

Compare the reports from before and after a change to walls, planes or BSP handling. The report
covers only the sampled views, so an empty one does not prove that a map has no holes:

```sh
cargo run --release -p redlink -- dev view-coverage -iwad DOOM1.WAD
cargo run --release -p redlink -- dev view-coverage -iwad DOOM2.WAD -file PWAD.wad -warp 4 --views 500
```

`redlink dev frame-stats` runs the game normally with vsync off. Once the scene is uploaded it
prints the CPU time of each startup phase (mounting WADs, decoding the map, building the level,
decoding textures and flats, building the scene, preparing assets, creating the window and renderer,
and uploading the scene, which excludes the GPU finishing the copy) and the scene's vertex,
triangle, batch and material counts. It then prints, every five seconds, the frame count and rate,
mean, p50, p95, p99 and maximum frame times, the surface size, the heading the view faced at the end
of the interval (a map angle in degrees), and how many frames sampled visible surfaces. The startup
line names the graphics adapter.

With `--turn` the view also turns 45 degrees after each summary, so eight intervals after the first
face every direction once from the same position. Interval *n* then covers the view turned *n* − 1
times. The turn is gameplay look input, which is dropped while a menu is open or when mouse capture
changes; check that the headings advance by 45 degrees.

With `--fire` player one holds fire throughout, as `actor-sim --fire` does, so a fight starts where
the map begins. `--god` keeps player one in god mode, so the fight goes on; a dead player stops
turning too. Each summary then also gives the missiles in flight and whether player one lives. Use
a map with at least 200 monsters to measure fights.

Each summary's second line gives the mean CPU time per frame spent running game tics and building
the world's sprites. A frame runs a tic only every few frames at high frame rates, so the
simulation's figure is its share per frame, not a tic's cost; `actor-sim` measures that.

The window cannot be resized in this mode. A compositor may otherwise maximize it shortly after it
opens, which silently mixed 1600x900 and 1920x1080 runs and changed every pixel-bound pass. A
summary whose surface changed during its interval says so. Compare runs only at equal surface sizes
and discard the first interval, which includes warm-up. GPU pass times are the steadiest figures.
Frame time is measured between iterations of the main loop on the CPU and includes waiting for the
GPU. Where the device supports timestamp queries, a second line gives the mean GPU time per pass
over the frames it timed: the scene or automap pass (separately for frames that wrote surface IDs),
the visibility reduction and the virtual-screen pass. The GL backend reports GPU timing as
unsupported, because its timestamps were observed running backwards between passes. A third line
gives the mean scene culling work per frame that drew the scene: clusters kept of those tested, draw
calls, the share of scene indices drawn, and the CPU time spent culling and recording the scene's
draws. A fourth line reports an occlusion probe of the interval's view: once per interval, the
clusters that passed frustum culling are drawn again depth-only against the finished depth buffer,
each in its own occlusion query, and the line gives how many had a visible sample and what share of
their indices was hidden. It bounds what occlusion culling at cluster granularity could reject. The
probing frame draws those clusters twice, which this frame's time includes. Some surfaces cannot
present without waiting for the display refresh, among them wgpu's GL backend outside Windows; the
option then warns that frame times may be capped at the refresh rate. With Mesa GL, `vblank_mode=0`
lifts the cap. Results are measurements of one system and scene, not benchmarks:

```sh
cargo run --release -p redlink -- dev frame-stats -iwad DOOM1.WAD
```

`redlink-probe OUT` records how the engine plays, so a change that must not change play can be
checked. It is a program of its own in `redlink-devtools`, not a `redlink dev` tool, so the game
doesn't contain it. It needs no IWAD option and runs on every processor thread. It plays every WAD
in the folder `--wads` names, the current folder by default. A PWAD runs on `freedoom2.wad`, or on
`freedoom1.wad` when it has episode maps, from the same folder. `--only NAME` keeps the WADs whose
file name contains NAME, and `--quick` covers fewer maps and points. It writes one text file of
digests per subject to the folder OUT, the WAD's subjects once per WAD:

* `numbers.txt`: what every line and sector special number means under each compatibility profile
  and map format, and which pickup and thing each type number is.
* `cheats.txt`: what typed cheats and near misses do.
* `intermissions.txt`: the normal and secret exits of chosen Freedoom maps, through every tic of
  the intermission, the episode map and the finale, with a key pressed every 3, 37 and 400 tics.
* `damaged.txt`: Freedoom 2's MAP01 with one lump broken at a time, and how far each copy gets
  through mounting, decoding, building the level and spawning the player.
* `games-WAD.txt`: on every map, four scripted games of 30 seconds, a third as long on maps with
  more than 5,000 monsters: ultra-violence; every compatibility switch flipped, in god mode;
  nightmare, fast and respawning, armed; and, for half as long, the easiest skill with ghost
  monsters. A seeded player walks, turns, uses, fires, hunts the nearest monster in sight and, in
  god mode, hops next to a monster now and then. Every tic is digested.
* `raster-WAD.txt`: on a grid of points over each of the first two maps, after two seconds of play:
  the sector found, the position check, whether five bodies fit, shots, sight and line crossings
  to the point before and to a far point.
* `pickups-WAD.txt`: on each of the first four maps, the player steps onto every kind of item, and
  then a fifth of the rest, in five states from fresh to armed, hurt and powered up.
* `lines-WAD.txt`: on every map without monsters, one line of each special and an even spread of
  the others, each used, shot, crossed by anything and walked over by the player, then seven
  seconds of play.

With `--against BASE` it compares each file with an earlier run's folder, prints `DIFF` and the name
of each that differs, and fails; or prints `SAME` and the number of files. It also fails when no WAD
matches or a WAD can't be played, such as a PWAD without its Freedoom IWAD.

`cargo xtask compare-play BASE` does both runs for what is staged and the commit BASE. It builds the
probe of each, plays both and compares them. Options after BASE go to both probes; without `--wads`
they play the WADs of the current folder:

```sh
cargo xtask compare-play HEAD --wads ~/wads
```

Everything it builds and records is in `compare-play` in the target folder, which one run at a time
can use. It keeps each probe it built, so the base of a series is built once. BASE must be a commit
that has `redlink-probe`. Use `--quick` for a first look only: it misses changes that a full run
finds.

The digests read positions, health, heights, lights, specials and the like by name, so a new or
renamed field in an engine struct leaves them the same until it changes play. State the engine keeps
private, such as a monster's momentum, shows only through what it does in later tics. The answers of
single engine calls are digested as their `Debug` text, and `numbers.txt` prints decoded specials
that way, so a change to one of those types changes the files that ask for it.

A geometry audit of DOOM1, DOOM2, Freedoom 1 and Freedoom 2 covered 109 maps with no unexplained missing surfaces. This checks generated surface coverage, not all BSP traversal or visual ordering behavior. Zero-length partitions and wide untextured steps have separate regression tests.

The `dev map-geometry` report without `--audit` is an integrity report, not a visual-correctness score. It records
closed seg chains, bounded and rejected BSP cells, and convex polygons accepted for fan
triangulation. It deliberately does not report a “rendered subsector” total: emitting triangles does
not establish correct sector coverage, absence of void slabs, or correct appearance from a player
view. Geometry changes must still be checked against rendered views, with `dev view-coverage`,
`dev snapshot` or image-based regression fixtures.
