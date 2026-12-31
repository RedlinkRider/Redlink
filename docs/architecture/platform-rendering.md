# Platform and rendering architecture

This document defines Redlink's platform and graphics boundaries. It applies to window creation, operating-system
events, user input, GPU access and frame presentation.

## Dependency direction

The current dependency direction is:

```text
redlink application
        |
        +----------> winit
        +----------> redlink-input
        +----------> redlink-ui
        |
        v
redlink-render ----> wgpu
        |
        +----------> redlink-resources
```

The application owns process lifetime and the platform event loop. The UI crate owns WAD-backed screen composition and
emits renderer-neutral sprite batches. The render crate owns CPU scene construction, GPU resources, and rendering
implementation. Neither presentation layer owns gameplay policy.

On native desktop startup, the application creates the window and renderer before loading the selected WADs and map on a
worker thread. For startup and new games the event loop waits up to 150 ms for the result before uploading and presenting
loading artwork. A quick load goes straight to its destination. A positive developer minimum bypasses that wait.
Longer loads show an animated loading screen,
also when starting at the title screen, without a map name there. Nothing is presented before the loading screen's
artwork is composed, so the window never shows an empty frame. The completed scene returns through a winit user event
and is uploaded on the event-loop thread, which retains ownership of the window and renderer. A new game composes its
loading screen from the resources already mounted before the first loading frame. After WAD mounts, a Doom resource
adapter resolves the logo, skull and status bar face pictures, font glyphs and the art of the IWAD's game mission only:
Doom tiles `FLOOR7_2` under a flying imp fireball, and Doom II, TNT and Plutonia tile `GRNROCK` under a flying spawn
cube and its spawn fire. Its items stack down from the top a gap apart, measured from the lumps, so none covers another.
When the face's row does not fit below a tall logo, the row is drawn over the centred logo, after it; the flyer is left
out when no room is left. It turns those assets and resource-backed map metadata into renderer-neutral background,
picture, text and animation elements. The shared `ScreenUi` owns placement and animation of pictures and text for
loading screens, menus, and overlays; the renderer consumes only sprite batches. UI code MUST NOT contain tables of
game-specific map or episode titles. The loading screen asks `ResourceStore::map_title` for the text and displays the
map marker alone when no title resolves.

The native window title stays `Redlink`. The loader reports stages to the event loop, which keeps the latest stage
until the artwork is ready. A stage change updates a centred text row and requests a redraw without uploading the
artwork again. When a saved game or a warp shows the loading message over the current view, a second line below it
shows the stage. An intermission that has no loading message keeps its page unchanged.

Unless the command line names a map or skill, startup loads no map: the worker decodes only the palettes and screen
pictures, and the session opens at the title screen. It cycles the IWAD profile's title pages for their tics, as
`D_DoAdvanceDemo` does without its demos, and keeps cycling while the menu is open. Each page is centred and pillarboxed
in black, as the Read This pages are. Any key or mouse button opens the menu; Escape and the function keys work as in a
game, and New Game loads the map as from a level.

The intermission and finale screens are laid out in the same 320 by 200 frame, centred and pillarboxed in black, and
shrunk whole on a viewport narrower than 4:3. A background wider than 320 overhangs both sides of the frame. The finale
text's flat is no picture but a pattern, so it tiles the whole screen, as Helion's does; only the text keeps to the
frame. A screen sprite can be `framed`, clipped by a scissor to the centred frame; the bunny scroll uses it so its
overhanging columns stay out of the black bars.

Winit owns native window integration and delivers input and window events to the application. Winit types stay at the
application boundary. Keeping SDL3 would have retained the system SDL library and the custom raw-handle bridge. Winit
covers the desktop window and input APIs Redlink currently uses. Native audio output uses CPAL through `redlink-audio`,
with playback commands delivered to its callback through a bounded SPSC queue. Audio output remains separate from
window and rendering ownership. `redlink-render` uses `wgpu` for GPU device access, command submission and presentation.
The application supplies owning native handle providers to the renderer through the raw-window-handle traits.

Options > Display > Window Size applies a preset to the open window;
the title bar maximizes or restores the ordinary decorated window. The window manager sizes a maximized window to its
work area, so system taskbars remain visible; Redlink does not enter fullscreen mode. The choice is saved as
`redlink_window_size`.

## Responsibilities

The application/platform layer owns:

* platform initialization and shutdown;
* window creation, preset sizing, maximized windowed state and high-DPI information;
* handling window events, mapping physical bindings and routing input;
* cursor capture and delivery of relative mouse motion to `redlink-input`; and
* coordinating surface recreation with the renderer.

The render crate owns:

* CPU scene geometry, materials, and surface IDs derived from decoded maps;
* wgpu instance, adapter, device, queue and surface state;
* surface format, present mode and capability selection;
* render pipelines, shaders, GPU buffers, textures and samplers;
* frame acquisition, command encoding, submission and presentation;
* the conversion of decoded resources and the CPU scene into its upload format (`SceneAssets`,
  `Renderer::upload_map_scene`);
* screenshots: `Renderer::screenshot` draws the next frame into a texture of its own and reads it back as RGBA8.
  `Renderer::screenshot_with_wipe` includes the active melt for headless frame checks; and
* recovery from documented surface errors without changing gameplay state.

A renderer made with `Renderer::new_headless` has no surface and no window. It draws only screenshots, into an sRGB
colour texture of the given size, and falls back to a software adapter when no hardware adapter is available.
Developer tools use it to render a view without opening a window.

The engine owns simulation state and gameplay interpretation of input. Platform events do not directly mutate game
state, and rendering consumes snapshots or explicit render data rather than owning simulation objects.

The renderer is expected to do as much work as the GPU can do well (see
[Performance](../engineering-standards.md#performance)). When GPU results feed gameplay, such as which surfaces were
visible this frame, the renderer reports them as opaque, Redlink-defined data. It reads them back asynchronously, and
the application resolves them to level line indices for the automap. The renderer never holds or mutates the gameplay
state those results inform.

## Screen UI space

Screen UI uses a logical space that spans the complete render surface. Its height is normalized to 200 units and its
width is derived from the current surface size (`surface_width * 240 / surface_height`); it therefore measures 320x200
at a 4:3 surface and grows wider on widescreen surfaces. The renderer does not letterbox or clip screen UI to a fixed
320x200 canvas. Its horizontal and vertical scales retain Doom's classic pixel aspect ratio, so WAD artwork keeps its
proportions while layouts can use the entire viewport. The 320x200 reference remains useful for classic asset placement,
not as the UI boundary.

The scene camera uses the same pixel aspect: world heights are drawn 1.2× taller than widths. A full-surface 4:3 view
spans 90° horizontally, the original's camera; wider surfaces keep its vertical view and show more to the sides, and
narrower ones keep 90° horizontally. Options > Display sets the horizontal field of view at 4:3 in five steps from 75° to
120°, with 90° as the default. Hor+ on wide displays follows the renderer's existing view policy.

The Doom view-size control uses `=`/numpad `+` and `-`/numpad `-` to select steps 2 through 12. Step 2 is Redlink's
smaller extension; the historical range begins at step 3. Steps 2–10 scale both viewport dimensions and keep the
full-screen view's scale, so the status bar crops the scene rather than shrinking it, and nothing is drawn under it. The
area around the view forms the viewport frame, tiled outside the scene viewport, including the space around the HUD when
the viewport is reduced or wider than the 320-unit status bar. The renderer prefers `GRNROCK` for a base IWAD with
commercial `MAP##` maps or `FLOOR7_2` for episodic maps, falling back to the other flat if needed and available. The
status bar uses the mounted IWAD's `STBAR`, number, key, face, and weapon-panel patches. It shows the ready weapon's
ammunition in the large counter, blank for the fist and chainsaw, health and armor percentages, the starting-weapon
panel, keycards/skulls, all four carried ammo counts, and all four ammo capacities. The complete 320-unit bar scales
uniformly to fit narrower logical screens. The panel shows the weapons owned, and the
[face](../glossary.md#monster-behavior) follows the player's health, damage, pickups and attacks. Step 11 fills the
surface with the [fullscreen HUD](../glossary.md#monster-behavior), using health, armor, and ammo pickup icons; red
digits show health and armor, while small yellow digits show carried ammo. The fullscreen HUD omits ammo capacities and
uses the IWAD font to label an ammo type when its pickup sprite is absent. Held key icons remain visible. It sits in the
bottom-left corner, ammo above health, armor and keys, so game messages keep the top. Step 12 fills the surface with
gameplay HUD elements hidden. The `SCREEN SIZE` value stays visible in the upper-right corner. Screen UI remains in
full-surface logical space.

### Custom HUD and screen UI layout

Measure the mounted artwork before laying out a custom HUD or screen UI. Use each lump or sprite's actual width, height,
and draw offsets, and each font glyph's width and advance. Do not assume different IWADs provide identical artwork
dimensions or origins.

Compute each element's visible bounds in logical screen coordinates after applying its final position, offsets, and
scale. Reserve space for the full extent of icons, labels, numbers, and their expected maximum values; align groups
using those bounds rather than guessed spacing. Include enough margin that adjacent elements remain distinct. HUD
elements must not overlap unless the layering is intentional and documented.

Review the rendered HUD with screenshots at narrow, 4:3, and wide surface ratios, across the HUD sizes that display it,
and with each supported IWAD's available art. Exercise dense states such as all keys held and maximum-width ammo values.
A successful build does not establish that a layout is readable or free of collisions.

* Images use the scene's two-byte texel format (palette index, coverage) and are packed once into one shelf-packed atlas
  with a 256-colour palette texture. A screen-image set beyond one device texture is rejected.
* Each placed image is one instance of one draw. The fragment shader fetches exact texels without filtering, so pixel
  art stays crisp and atlas neighbours cannot bleed.
* A placed image can be a rectangle with the lines of the automap instead, for the minimap of a WAD's status bar. It uses the automap's buffers, as only one of the two shows at a time.
* Placed images are drawn in order in a colour-only pass after the scene or automap, so one pipeline serves both and
  frames without placed images pay nothing.
* `redlink-ui` lays out available `STCFN` glyph pictures from mounted WADs and lays out strings as ordinary screen
  sprites. `ScreenFont` uses each glyph's width and draw offset, supports spaces, tabs, line breaks and lowercase input.
  `ScreenUiBuilder` composes pictures, timed animations, and left-, centered-, or right-aligned text. The resulting
  `ScreenUi` supports dynamic text and visibility; the renderer only draws its sprite batches. Layout positions and
  pointer hit testing use the full viewport logical space.
* Escape opens the classic main menu using WAD pictures (`M_DOOM`, `M_NGAME`, `M_OPTION`, `M_LOADG`, `M_SAVEG`,
  `M_RDTHIS`, `M_QUITG` and animated `M_SKULL` cursor frames). The Doom-font fallback covers missing patches. It pauses
  the running map and releases mouse capture; arrow keys, pointer hover and left-click select entries. Resume closes it
  and recaptures the pointer; unsupported game actions remain visible but inactive. Quit Game (or Q) asks first with one
  of the game's eight quit messages; Y quits, and N, Space or Escape return to the menu, as in `M_QuitDOOM` and
  `M_Responder`. Read This (or R) shows the help screens as the 1.9 executables do: `HELP2` then `HELP1` in Doom, and
  `HELP` alone in Doom II, whose main menu drops the item and sits 8 pixels lower. Enter, Space or a click turns the
  page. The page blacks out the frame, border included, and is centred; wider art keeps its width (see [Screen
  aspect](../engineering-standards.md#screen-aspect)). Options (or O) opens Redlink's own menu, a list of categories set
  in the IWAD's font: General Settings, Keybindings, Mouse Controls, Controller Setup, Gameplay,
  Compatibility, Display, Audio,
  Automap, HUD, Accessibility, Player Settings and Developer Tools. Categories without settings yet
  say so. Accessibility settings change only what is drawn: the simulation bobs, tints and lights as ever, and each draw
  takes out what a setting removes (`Accessibility` in the app). Developer Tools exists only in builds with the `devtools`
  feature; see [Developer switches](../developer-tools/switches.md). Keybindings lists the keys and mouse controls under
  headings; select a player action and press Enter to bind a key or button, or Escape to cancel. Bindings are saved in
  `redlink.cfg`. The other rows repeat the keys the window, automap and menus handle. It leaves out the free-flight
  camera, automap panning and menu hotkeys. Left, Right and
  Enter change a setting, which is saved in [`redlink.cfg`](../redlink.cfg.example). Screen size spans view sizes 3 to
  11, or with a WAD's own status bars up to 12 and one more for each bar after the third, and mouse sensitivity 0 to 9 scales mouse motion by `(sensitivity + 5) / 10`, so the default of 5 leaves it
  unchanged. The classic Options page (`OptionsDef`) is kept in the code but not shown. Its detail level only exists as
  F5, which reports `DETAILHI` or `DETAILLO` without changing the view. End Game asks with `ENDGAME` and, on Y, leaves
  the level, intermission or finale for the title screen with a wipe; outside a game it does nothing, as with `usergame`
  unset. The menu also opens over the intermission and finale, which wait while it is
  open. In the game, the function keys work as in `M_Responder`: F1 opens Read This, F4 Sound Volume, F5 toggles the detail level, F8
  messages, F11 gamma, and F10 asks to quit, where N returns straight to the game. F7 asks to end the game in the same
  way. F6 quicksaves and F9 quickloads after a question; see [Saved games](saved-games.md). F2 and F3 wait for the Load
  Game and Save Game menus. F12 opens a separate Redlink developer menu during a level.
  `--dev-double-escape-quits` restores quitting on a second Escape press while the classic menu is open. Doom menu
  artwork remains centered as the viewport expands; developer labels and mouse hit testing use the full viewport
  transform, including widescreen area beyond the classic 4:3 layout reference.
* Damage, pickups and the radiation suit tint the view through the original's `PLAYPAL` palettes; see [Classic scene
  rendering](classic-rendering.md#decision-palette-indices-and-the-colormap-on-the-gpu). Options > Accessibility weakens
  the red and gold ones by scaling the count that picks the palette. The screen renderer also supports a blended colour
  wash before screen sprites, which nothing uses now, and a gold colour translation for the selected menu row.

## World sprites

The renderer accepts palette-indexed world sprites separately from screen sprites. A packed atlas keeps upload cost
bounded. It can grow to the texture size that the graphics card allows, as the sprites of a level with many monsters of
its own need more than the 8192 texels every card has. Each placement carries its world origin and reads its current
runtime sector light during sprite sync. This follows the sector-light choice in
[`R_AddSprites`](https://github.com/id-Software/DOOM/blob/master/linuxdoom-1.10/r_things.c): effect sectors change the
colormap used by their decorations as well as by their walls. The vertex shader faces each image toward the camera,
places pixels using the picture's Doom left/top offsets, and preserves one map unit per source pixel. Transparent pixels
are discarded and the remaining texels use the same light palette and map depth buffer as the walls. Classic Doom
definitions also retain whether an object spawns from the floor or hangs from the ceiling, including the source object
height used to place it.

The app resolves the same editor-number appearance table for every classic Doom map. It covers scenery and pickups, and
keeps `MF_SOLID` classification alongside each appearance; the renderer does not use that classification to decide
gameplay collision. Supported static-object spawn-state cycles advance from level tics. Monsters, missiles and effects
are drawn from their [actor states](actors.md#runtime-states), in the rotation the camera sees and interpolated between
tics. Non-Doom format definitions remain TODOs. Unrecognized or missing pictures do not remove their source map records;
they remain in the runtime's retained map snapshot. Each frame, floor and ceiling spawn heights are resolved from the
sector's interpolated plane heights, so floor decorations ride rising platforms and ceiling-attached objects follow
moving ceilings without changing their map height offsets.

Recognized world sprites are culled against the active camera frustum before GPU submission. The culler uses each
current picture's dimensions and lump offsets to keep partially visible billboards, and leaves placements retained for
later camera views.

## GPU pass timing

`crates/render/src/timing.rs` times passes with timestamp queries when the adapter offers `TIMESTAMP_QUERY`, which the
renderer then requests. A timed frame writes timestamps at the beginning and end of each pass through the pass
descriptors (core WebGPU, no in-pass queries), resolves them, and reads them back asynchronously with one readback in
flight; frames in between are not timed. Results are accumulated per pass and taken by `dev frame-stats`. On the GL
backend timing is disabled: Mesa GL timestamps were observed running backwards between passes. Measurements apply to the
system and scene measured and are not benchmarks.

Baseline before changing batching or uploads (`dev frame-stats`, release build, Vulkan, Intel UHD Tiger Lake GT1, start
view, two runs each):

| Map | Lines | Triangles | Batches | Materials | Textures ms | Scene ms | Upload ms | Main pass ms |
|---|---|---|---|---|---|---|---|---|
| Freedoom 2 MAP01 | 1,274 | 5,258 | 2,306 | 85 | 69 | 1.3–1.6 | 3.3–3.5 | 2.65 |
| Freedoom 2 MAP12 | 7,245 | 28,124 | 11,191 | 248 | 67–70 | 6.7–7.0 | 9.2–9.7 | 4.6–4.7 |

Startup is dominated by composing every wall texture in the mounted WADs, although a map uses only some of them; flats
take about 1 ms. Resolving each patch name by key instead of scanning every lump, and decoding each patch once, cut
composing from 67 to 47 ms (Freedoom 2). Composing each texture on first use instead cut texture loading to 21 ms, most
of it decoding every patch, with 1–2 ms more in building the scene, which now composes the textures it uses. Decoding
the patches in parallel (12 hardware threads) cut texture loading further to 6–7 ms. Creating the window and renderer
took a further 48–72 ms. Building the scene takes a few milliseconds. Each batch is one draw call, and batches merge
only consecutive geometry of one material in map order, so the scene has 50 to 80 times more batches than materials; the
main pass time grows with them. The whole map was then drawn every frame, without culling.

The scene builder now orders geometry by material (`crates/render/src/scene/mesh/grouping.rs`), so each material is one
batch; only switch surfaces keep batches of their own.

Ordering adds 0.3–0.5 ms to building the scene. Frame time fell more than the main pass did, so issuing the draw calls
was much of the earlier cost. The pipeline depth-tests every surface without blending, so draw order does not change the
image, except where two surfaces coincide exactly; there the first drawn now differs.

The main pass then scaled with window pixels, and a build that never discarded took half as long, because a pipeline
whose shader may discard loses early depth rejection. Materials with a transparent texel (6 of 248 on Freedoom 2 MAP12)
now use their own pipeline, drawn after the opaque one. Measured A/B (valid alternating runs; runs that caught keyboard
input and showed the automap were discarded): main pass 1.41–1.59 → 0.81 ms on Freedoom 2 MAP01 and 1.91 → 0.85–0.95 ms
on MAP12. The rest is overdraw that early rejection removes only where nearer surfaces happen to be drawn first.

Alternative considered: a depth-only pre-pass over opaque materials, so each visible pixel is shaded once. Measured A/B
on settled views, two alternating runs each, main pass: 0.75 → 0.63 ms on Freedoom 2 MAP01 and 0.93 → 0.81 ms on MAP12.
On larger scenes, geometry can dominate the pass, so view-dependent culling comes first; the pre-pass can be evaluated
again once culling has cut the geometry drawn.

For culling, the scene builder then splits each material batch into clusters by 1,024-unit map cell (`SceneCluster`),
each with an index range and its horizontal bounds. Cells are ordered along a Z-order curve, so clusters that are
neighbours in index order tend to be neighbours on the map, and visible ones can be merged into one draw. Cluster
splitting adds some scene-build work; track its cost alongside draw-time savings in the repeatable workload suite.

Each frame the renderer then tests every cluster's bounds against the view frustum
(`crates/render/src/scene/culling/mod.rs`) and draws the visible clusters of a batch, merging neighbours in index order
into one draw. The vertical extent of every cluster was then the lowest to highest live plane height of the map, so
moving sectors and pitched views stayed conservative; each cluster now spans the live heights of the planes its own
vertices follow, widened by how far a masked middle texture hangs past them (see [Visibility and
culling](visibility.md#current-state)). Use fixed camera paths and repeated measurements to evaluate culling benefit and
the remaining per-pixel cost of sky shading across the representative workload suite. Drawing the sky material after
other opaque surfaces can allow early depth rejection of hidden sky pixels, but needs controlled measurements before
adoption.

### GPU buffer layouts

The renderer's `repr(C)` structs are byte-uploaded through bytemuck. Keep
`repr(C)` on all of them. Pod derivation requires an explicit representation
and rejects implicit padding. Field order must agree with WGSL buffer layout
or the wgpu vertex attributes. Rust alignment alone does not establish WGSL
uniform or storage layout.

| Rust type | Bytes | Layout contract |
| --- | ---: | --- |
| world::Camera | 112 | world.wgsl Camera, matrix at 0, vectors at 64, 80, 96 |
| world::GpuSprite | 52 | world.wgsl vertex inputs, offsets 0, 12, 28, 36, 44, 48 |
| map::GpuMapLine | 20 | map.wgsl vertex inputs, offsets 0, 8, 16 |
| map::MapUniform | 64 | map.wgsl MapView prefix, palette uploaded separately at byte 64 |
| screen::GpuSprite | 36 | screen.wgsl vertex inputs, offsets 0, 8, 16, 32 |
| screen::ScreenUniform | 16 | screen.wgsl Screen, vectors at 0, 8 |
| screen::BorderUniform | 48 | screen_border.wgsl Border, vectors at 0, 16, 32 |
| screen::FlashUniform | 16 | screen_flash.wgsl Flash, vector at 0 |
| fuzz::FuzzUniform | 16 | world and screen shaders, vec4 at 0 |
| wipe::MeltUniform | 16 | wipe.wgsl Melt, vec4 at 0 |
| scene::CameraUniform | 112 | scene.wgsl Camera, matrix at 0, position at 64, forward at 80, lighting at 96 |
| scene::GpuVertex | 64 | scene pipeline attributes at 0, 12, 20, 36, 44, 52, 56 |
| scene::SkyUniform | 48 | scene.wgsl SkyCaps, vectors at 0, 16, 32 |
| scene::GpuCluster | 32 | gpu_culling.wgsl Cluster, vec3 at 0 and 16, explicit padding |

Vertex attributes use wgpu offsets and strides, so their packed vec3 fields
need not have WGSL storage alignment. For uniform and storage buffers, preserve
the explicit padding and check offsets against WGSL when changing fields.

### Draw order of clusters culled on the GPU

Where two surfaces meet, both can cover the same pixel at the same depth, and the one drawn last shows. The draw order
must therefore be the same every frame, or such pixels flicker in a still view.

`crates/render/src/scene/gpu_culling.rs` keeps one indirect draw per cluster, in cluster order. The compute pass
(`gpu_culling.wgsl`) writes only its instance count: 1 for a cluster that may be in view, 0 for any other. Each batch
then submits all its draws with one `multi_draw_indexed_indirect_count` call. The order is the one CPU culling uses, so
both draw the same picture.

Earlier the pass packed the visible draws together through an atomic counter. That submitted fewer draws, but ordered
them by whichever GPU thread came first, and one or two pixels flickered on SOS_Boom.wad MAP32.

The count passed to the call is always the batch's full cluster count. The plain `multi_draw_indexed_indirect` needs
none, but wgpu 30 validates each of its draws on the CPU, thousands per frame on large maps.

Timings against CPU culling are in [Visibility and culling](visibility.md#measurements).

## GPU validation in tests

naga validation in unit tests checks each shader alone. Mismatches between a shader and its pipeline or bind-group
layout surface only when wgpu creates the pipeline. `DevicePipelines` holds every pipeline the renderer creates at
start-up, and the `tests::gpu` smoke test builds it on any available adapter for two output formats; a new start-up
pipeline belongs in `DevicePipelines` so the test covers it. Without an adapter or device the test prints `SKIPPED` and
passes; that is an environment limitation and must not be reported as a passed GPU check. Draw-time validation
(attachment formats, bindings set at draw time) is not covered.

## Dependency configuration

Winit enables raw-window-handle 0.6, X11 and Wayland. The Wayland client library is loaded at runtime. The application
creates the window in winit's `resumed` callback and retains shared ownership with the GPU surface.

The wgpu dependency has default features disabled and explicitly enables the DX12, Metal, Vulkan, GLES and WebGPU
backends together with WGSL, standard library support and its recommended locking implementation. Backend availability
still depends on the compilation target and runtime graphics drivers. Supporting a backend in the dependency graph is
not a claim that Redlink has implemented or tested that target.

The renderer passes winit's owned display handle to the wgpu instance and uses the safe surface API with a shared window
handle. The renderer uses the same window provider when recreating a lost surface. Window creation, events and
presentation run on the application thread.

`pollster` is used only to complete wgpu's asynchronous adapter and device requests during synchronous application
startup. It is not an application async runtime.

## Graphics backend selection

Redlink renders through wgpu rather than an API-specific renderer. Automatic selection is the default: wgpu chooses a
compatible adapter and native backend from those compiled for the target. Vulkan and GLES are available on Linux,
Direct3D 12 on Windows, and Metal on Apple platforms. Rendering code and WGSL shaders must remain backend-neutral;
narrowly documented driver workarounds are the only intended exception.

On Linux, wgpu's GL backend needs the window system's display connection when its instance is created. The owned display
handle keeps that connection alive for the instance, for both Wayland and X11.

wgpu 30's GL backend offers only vsync-paced (`Fifo`) presentation outside Windows, so vsync cannot be turned off there;
`Renderer::set_vsync` reports this. On the system above, GL frames were held at the refresh rate (10.0 ms at 99.9 Hz
under Wayland, 7.0 ms at 144 Hz under XWayland). With Mesa's `vblank_mode=0`, GL took 3.9 ms against Vulkan's 2.8 ms per
frame under Wayland, and 2.5–2.6 ms against 1.4 ms under XWayland (p50, Freedoom 2 MAP01, alternating runs).

The [`--renderer` option](command-line.md#initial-option-surface) accepts `auto`, `vulkan`, `gl`, `dx12`, and `metal`.
The default, `auto`, honors wgpu's `WGPU_BACKEND` setting. An explicit choice overrides that setting and restricts
adapter discovery to that backend.

The Linux Vulkan and GL runs above are evidence for those tested configurations, not a general support claim. Direct3D
12 and Metal frame presentation remain unverified. `redlink dev gpu` reports available adapters, their backend, device
type and driver, and the automatic choice; it does not verify that a backend can present a frame.

The surface follows the platform-provided pixel dimensions up to the device's texture limit. Above that limit, the
renderer scales both dimensions by the same factor. Frame layout uses the resulting render size, and the app maps
window-relative pointer coordinates into that size before menu hit testing.

## WebAssembly browser target

The experimental `wasm32-unknown-unknown` build is [archived](../web-build.md) after compilation failures.
Its runtime remains unverified. This section describes the intended design. The
browser path uses winit's canvas and event loop, and wgpu's browser WebGPU backend with a WebGL2 fallback. GPU
initialization is asynchronous. The app attempts WebGPU first and retries on a fresh canvas after a recoverable
initialization error, since a canvas can only acquire one context type. The event loop binds to the canvas selected by
GPU initialization. The renderer uses the canvas as a browser surface without a native display handle. Visible-surface
sampling requires compute shaders and is unavailable on WebGL2. The launch page accepts an IWAD from a local file picker
and parses its bytes in memory. The archived notes include browser controls and local build commands.

The browser path is an additional application target. It does not change the native desktop boundary or imply support
for command-line, filesystem-backed configurations, save files, or every browser and graphics adapter. Verify each
browser target with a real launch before describing its runtime support.

The locked web-rendering dependency closure inspected for this target contains no Apache-2.0-only crate; wgpu and its
browser-side dependencies use MIT-compatible options.

## Supporting dependencies

Supporting crates are introduced when the subsystem that owns their use is implemented, rather than being added as
unused workspace dependencies.

* `glam` does the camera, transform, projection and render-geometry math. Gameplay-domain units and invariants stay
  explicit at API boundaries.
* `bytemuck` converts Redlink-owned GPU vertex, index and uniform representations for buffer uploads. It is not a parser
  for untrusted WAD bytes; external content goes through validated `crustywad` decoding before conversion to GPU data.
* `bitflags` and `slotmap` are not used. Map flags are read from their retained raw values, and actors live in an
  engine-owned arena with generation-checked `ActorId`s. Reconsider them if a need appears that these do not cover.
* `byteorder` is not planned as a direct dependency. Standard integer byte conversions cover isolated fields, while
  structured Doom-format decoding is already owned by `crustywad` and its parsing stack.

## Current scope

The application creates a resizable, high-DPI winit window and owns its event loop. `redlink-render` creates and
configures the wgpu surface, adapter, device and queue, then clears and presents each frame. Pixel-size changes,
minimization, temporary surface unavailability, outdated configurations and lost-surface recreation have explicit
handling.

When an IWAD is supplied, the application selects and strictly decodes a map, then builds the map scene in the render
crate. Invalid optional `BLOCKMAP` acceleration data is discarded after an otherwise strict decode, because rendering
does not consume it. The renderer uploads that backend-neutral scene into vertex and index buffers plus a per-sector
plane-height storage buffer that the vertex shader resolves heights and pegged texture coordinates from, uses a
WebGPU-style perspective camera and depth buffer, and draws material batches with composed classic wall textures and
flats. Materials are palette-index textures with nearest filtering and repeat addressing, shaded through the `COLORMAP`
by sector light as described in [Classic scene rendering](classic-rendering.md). Only a two-sided line's middle texture
discards its transparent texels; elsewhere they show palette index 0, so walls never open holes into the world
([No holes in the world](../engineering-standards.md#no-holes-in-the-world)).

The dependency-free `redlink-input` crate defines device-independent semantic `Action`s and held `InputState`, including
one-shot requests, plus per-update `CameraInput` values containing movement axes and relative look. The app routes winit
events to menus, the automap, or the gameplay bindings. It maps gameplay keys and mouse buttons to actions and delivers
captured mouse deltas to `redlink-input`. It also owns key repeat filtering, focus handling, and session policy. The app
translates the resulting gameplay input into engine `PlayerCommand`s and applies camera input to its player-follow
camera or separate free-flight developer camera; `N` selects which view is active. The free-flight camera keeps its own
pose while inactive. The normal player view derives its position from the engine's `f64` map-space body; a checked
adapter converts finite, representable values into the renderer's `f32` coordinates. Pitch does not affect movement; the
engine uses it only to [aim shots](player-movement.md#decisions) that autoaim finds no target for.

Keyboard routing first classifies each physical event against scene, menu, quit-setting, and capture state, then applies
the resulting app action. Escape and F12 menu behavior take precedence when a scene is active; without a scene, Escape
releases capture or requests window exit. An active menu consumes gameplay keys and releases. Outside menus, admitted
key presses and releases are offered to the automap before gameplay input; repeated and synthetic presses are ignored.
The classifier changes no window, menu, or automap state; the winit adapter applies menu actions, capture changes,
redraw requests, window exit, and automap state.

Gameplay simulation has a separate boolean control. When enabled, the engine advances the player and world; with the
developer camera active, player movement and use input are neutral while world time continues. When disabled, player and
world state stop advancing while the selected camera can still be controlled. Only `--dev-freeze`, an open menu and the
screen melt disable it, as [Simulation never stops](../engineering-standards.md#simulation-never-stops) requires.
`--dev-free-flight` starts with the developer camera selected, and `N` changes the view; neither stops the world. Escape
opens the Doom menu and releases the mouse; closing the menu resumes play and recaptures it. `--dev-double-escape-quits`
changes the second Escape to quit, and F12 toggles the developer menu. A click outside a menu captures an uncaptured
mouse. Focus loss clears held input and releases the mouse; a capture dropped that way resumes when focus returns, while
a mouse released by opening a menu stays released. Capture tries a cursor lock first and falls back to confinement. Only
a focused window with an active capture consumes raw mouse motion. A frame that cannot be presented because the surface
is suspended or unavailable is retried after a short event-loop wait. Drawing happens on redraw events. Before normal
presentation, the renderer lets the application notify winit so Wayland can align the next redraw with the compositor.
Frame statistics mode bypasses that pacing and requests unpaced presentation where the graphics backend supports it.

The scene builder currently supports classic Doom-format maps only. One-sided lines use their middle texture, while
two-sided lines use lower and upper textures for height differences around the opening. Classic offsets and upper/lower
pegging flags are applied. The renderer reconstructs every plane polygon from the BSP cell: it clips a map-wide seed
through the path to the leaf, then applies the inward half-planes of the leaf's explicit segs, using the authored
linedef where a rounded seg has a unique, supported carrier. A subsector's seg run is not assumed to be its complete
polygon boundary, because BSP partition edges are commonly implicit in that run. Closed seg chains are recorded only as
diagnostic provenance, not as an alternate rendering path. A reconstructed cell that still touches the artificial seed
is skipped as unbounded instead of becoming a surface in non-playable void. These planes provide world-aligned,
repeating floor and ceiling flats. `F_SKY1` planes are drawn as the classic sky backdrop, and two-sided middle textures
once in their opening. Classic animated textures and flats change through a per-batch material table. Separately, the
engine now builds gameplay-owned runtime topology, locates sectors through the loaded BSP, rebuilds an overflow-safe
collision line grid, and simulates player collision, stepping, gravity, wall sliding and grounded damping. Actors, every
classic line and sector special and all their movers run on the world tic; see [Sector
movers](sector-movers.md) and [Actor architecture](actors.md).

The map runtime is deliberately split into BSP traversal and geometry modules, but that boundary must not imply that seg
fragments alone are exact subsector geometry. An earlier implementation made that mistake after the split: it required
each seg run to close, dropping leaves with implicit partition edges; convex-hull fallbacks then invented surfaces
across the missing boundaries. Plane reconstruction therefore remains owned by the BSP-cell algorithm, with ordered
polygon clipping as a tested invariant. The headless geometry command checks cell boundedness and fan-triangulation
validity; rendered or image-based checks remain necessary for visual correctness. See [BSP partition and SEG
rounding](classic-rendering.md#bsp-partition-and-seg-rounding) for the carrier identity, direction-preservation and
fallback rules. The earlier title-image upload path remains renderer capability but is not the current IWAD startup
presentation.

Known gaps in drawn geometry are in the [map compatibility log](../compatibility/map-log.md); `redlink dev
view-coverage` and `dev map-geometry` look for new ones. Redlink is intended to support maps substantially larger than
ordinary IWAD levels; renderer performance must be characterized with the representative workload suite rather than
inferred from one map.

Redlink draws from the WAD's own nodes and has no node builder. Reading a WAD's node records and using subsector data
for geometry must not be mistaken for an established BSP architecture. Culling follows [Visibility
and culling](visibility.md#decision). Future work must revisit plane reconstruction, spatial indexing, visibility,
batching, GPU uploads and profiling together, and must not treat one map as a maximum-size target.
