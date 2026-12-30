# Classic scene rendering

This document records how Redlink reproduces the look of classic Doom's software renderer on a GPU: what is drawn from
the original data, which decisions were taken, and what is still missing. It complements [Platform and rendering
architecture](platform-rendering.md), which owns windows, GPU access and presentation.

## Sector lighting

### Decision: palette indices and the COLORMAP on the GPU

Classic Doom never darkens colours arithmetically. A surface is drawn through one of the 32 light rows of the `COLORMAP`
lump, which remaps every palette index to the index of a darker colour chosen by the artists. Redlink keeps that model.
Materials are uploaded as palette indices with a coverage byte (`Rg8Unorm`, nearest filtering), the application composes
a lit palette texture (256 palette colours by one row per colormap), and the fragment shader picks the row and looks the
colour up. The result is the original palette and its banding, not an interpolation.

The row follows the classic tables:

* A sector light level becomes one of 16 light steps (`level >> 4`); each step starts four rows darker than the next.
* A wall along the map X axis is one step darker and a wall along the Y axis one step brighter, as in the original.
* Nearby surfaces are brighter. Walls and planes use the two classic tables (`scalelight` and `zlight`) for an unscaled
  320-pixel-wide view, expressed as functions of the distance along the view direction, so shading does not change with
  window size or field of view.
* A weapon flash adds extra light, one or two light steps, to every sector for as long as it shows (`extralight`). The
  renderer takes it with the camera, so walls, planes and world sprites brighten together.
* The weapon is lit by the player's sector and the extra light at the brightest row of that step, as a wall right in
  front of the view (`R_DrawPlayerSprites`); a bright state takes row 0. Screen sprites carry an optional colormap row,
  and the screen palette holds the plain palette followed by the lit rows, so the status bar and menus stay unlit.

`redlink_render::classic_colormap_row` is the CPU reference for the shader. Its unit test rebuilds both original tables
with their fixed-point steps and compares every light step at several depths.

The light level of every sector is a storage-buffer table read in the vertex stage, like plane heights, and each vertex
names its sector and surface kind. A wall is lit by the sector its side faces, and a plane by its own sector or the one
a [light transfer](line-specials.md#light-transfer) names. Light changes therefore need one small buffer write and no
vertex upload.

Alternatives considered:

* **Multiply RGB textures by a brightness factor.** This keeps RGBA materials and is the usual hardware approach, but it
  yields colours outside the palette and loses the hand-tuned darkening ramps that define the classic look.
* **Bake the row or light level into vertices.** This avoids the table but requires a vertex re-upload for every
  flickering or glowing sector.

The player's view palette (see the glossary) switches the whole screen to another PLAYPAL palette, as the original's
`I_SetPalette` does: the scene colormap, the world-sprite lit palette, the screen palette and the automap palette are
rewritten in place from colours prepared for all 14 palettes at load. The pain, pickup and radiation suit tints use
PLAYPAL's own colours.

### Decision: things of other colors are other pictures

A thing that a patch gives other colors gets pictures of its own when the level loads: `SpriteDecoder` applies the
[palette translation](../glossary.md) to the palette indices and keeps the result by lump, mirroring and table. Things of
one sprite can so stand side by side in different colors, and drawing knows nothing of it. The original instead
translates each column as it draws (`R_DrawTranslatedColumn`). A table for each thing in the shader would do the same,
but needs another lookup for every texel of every thing, to save a few small pictures.

### Decision: true colors under the COLORMAP

A PNG may have colors that the palette lacks. Such a picture is uploaded with a second texture that holds them, and the
shader takes the color from there where it has one. This is decided for each picture by itself: one in Doom's own format,
or one that only uses colors of the palette, is drawn as described above.

The `COLORMAP` does not say what becomes of another color in the dark. `Tints` therefore sums up each of its rows as one
matrix: the least-squares fit from the palette's colors to those that the row gives them. This follows whatever a WAD
puts there: its own ramps of darkness, the colormap of a colored sector, invulnerability's grays, and the red view of a
hurt player, for which the matrices are fitted again. A row that lights each color in its own way, as one that only
keeps the reds, can only be followed on average. Row 0 of the game's palette shows true colors as they are. The gamma
correction is a curve, so the shader applies it after the matrix; the color blind filter is part of the fit.

Things have their pictures in one atlas, and so do screens, menus and the weapon. Each gets a second atlas for true
colors, with the pictures in the same places, only if one of them has any. A selected menu line turns the reds of the
font into gold; a true color takes the gold of the palette index nearest to it, or stays if that is not one of these
reds.

The nearest palette index of every texel is uploaded as well. The caps of a sky are found by it, and a sky in front of
another is still drawn in palette colors only. A true color texel takes six bytes of graphics memory instead of two.

Alternatives considered:

* **One brightness factor per row.** Simpler, but colored sectors, damage and invulnerability would leave true color
  pictures as they are.
* **A lookup table over all colors for each row.** Follows a row more closely, but is made again for each palette, and
  steps from one color to the next where the palette has few.

### High-resolution pictures

A WAD can bring larger versions of pictures between ZDoom's markers `HI_START` and `HI_END`. Everything that measures a
picture, such as the alignment of walls, menus and the reach of a thing, uses the ordinary one. Only the texels come from
the larger one, and `drawn_size` tells the renderer what size they fill. So play and layouts do not depend on it.

The larger pictures are kept beside the ordinary ones. If those of things or of screens do not fit into one texture of
the graphics card, or a wall's is too large for one, the ordinary ones are drawn. The loading screen and a sky in front
of another always use the ordinary ones. Skies on fire do, too, as the fire is made for that size.

F11 steps through five gamma correction levels, from off, and says which in the original's words (`GAMMALVL0` to
`GAMMALVL4`). Options > Display steps the same level both ways without the message, as its row shows the level. The
renderer brightens every palette it receives, so the scene, automap, sprites, weapon, status bar and menus brighten
together; changing the level sends the view palette again. Each level raises colours to the power `1 / (1 + level / 4)`,
Redlink's own curves rising like the original's `gammatable`, which is not copied. The level is saved as `usegamma` in
`redlink.cfg`.

Options > Accessibility > Color Blind Filter changes the same palettes before gamma (`ColorBlindFilter`), so it covers
everything drawn and costs nothing while the palette stays the same. It simulates what a player without red, green or
blue cones sees (Machado, Oliveira and Fernandes, 2009, severity 1.0, in linear RGB) and moves what they miss into the
channels they do see (Fidaner, Lin and Ozguven, 2005). Greys stay as they are.

Shadow actors, such as the spectre, and an invisible player's weapon are drawn as fuzz (`R_DrawFuzzColumn`): where the
sprite covers, the scene behind it shows one classic pixel up or down, darkened by the factor of colormap 6. The
original reads the frame buffer it is drawing; Redlink copies the frame after the scene and the lit sprites, then draws
the fuzz sprites in their own pass, tested against the scene's depth without writing it, sampling the copy. The weapon
samples the same copy in the screen pass, in its place among the screen sprites, and blinks back in invisibility's last
128 tics (`R_DrawPSprite`). The shift follows a hashed pattern of classic pixels that changes every tic, Redlink's own
in place of the original's offset table; `fuzz.wgsl` holds it for both shaders. The surface must allow copies; where it
does not, shadow actors and the weapon are drawn as usual.

World sprites keep their Doom origin and patch offsets. Their texels below the containing sector's current floor are
clipped in the world-sprite shader, including on moving floors; placement does not shift sprites to compensate for
picture offsets.

Invulnerability and light amplification give the view a fixed colormap (`fixedcolormap`): the inverse greys of COLORMAP
row 32, or row 1, which every wall, plane, world sprite and the weapon take whatever their light or brightness, blinking
off in the power's last 128 tics. The sky keeps its colours, as in the original, unless the compatibility flag
`sky_unaffected_by_invulnerability` is off; the sky's edge caps follow the sky. Light is constant across a
surface in depth bands exactly as in the original, so there is no smooth falloff. A resource set without `COLORMAP`
cannot start a map.

### Compatibility status

* **Partial**: sector light levels on walls and planes, including sectors whose light an effect animates (see [Line
  and sector specials](line-specials.md#sector-light-effects)); a changed light table is uploaded once per frame.
  * Evidence: the table test above; scene tests for the sector and surface
    kind of walls and planes. Freedoom 0.13 `E1M1` was rendered offscreen
    through the repository's shader on lavapipe (Vulkan) and inspected by eye
    for banding, wall contrast and darker sectors; no image is committed.
    * Exclusions: the limitations listed above and comparison against a reference software-renderer image.

## Screen wipe

The original melts the old screen away when the game changes screens (`wipe_doMelt`): the screen is cut into columns two
classic pixels wide, each sliding down by its own distance until the new screen shows everywhere.

### Decision: capture by drawing once more

The renderer keeps no copy of presented frames. Before a change of screen alters what it draws,
`Renderer::capture_wipe_start` draws its current state once more into an offscreen texture, so frames without a wipe
cost nothing. Each frame of the melt then draws that texture over the new frame in one fullscreen pass, every column
shifted down by the distance in classic rows that `Renderer::set_wipe` gives, read from a one-row texture so that WebGL
2 needs no storage buffer. The columns span the surface's width at their classic width, so wide screens melt in more
columns.

The app captures the screen when the original's game state changes: from a level to the intermission, from the
intermission to the finale, before a new game or the next map loads, and when a dead player restarts the level
(`G_DoReborn`). The melt starts once the new screen is drawn, after any loading. Each column starts up to 15 tics late,
every neighbour within a tic of the last; a started column falls one row more each tic until it falls 8 rows a tic, so
the melt takes under a second and a half. As in the original, no game tics run while the screen melts. The debug menu's
SCREEN MELT entry turns the melt off for the session.

## Sky

### Decision: sky surfaces with depth, sampled by view direction

A plane whose flat is `F_SKY1` is open sky. The classic renderer fills its screen area with a backdrop: the texture
column depends only on the view angle and the row only on the screen row, so the sky never shows perspective and does
not move as the viewer walks. Redlink emits such planes as ordinary geometry with a sky surface kind. The fragment
shader ignores their texture coordinates and samples the map's sky texture from the direction between the eye and the
fragment (`redlink_render::classic_sky_texel` is the CPU reference):

* 1024 texture columns span a full turn, counted counterclockwise from map east, so a 256-wide sky repeats four times
  and appears mirrored, as in the original.
* Row 100 lies on the horizon and row 0 on the top edge of the classic full-height view, at view slope 100/160
  (`SKY_TOP_SLOPE`). This calibration is fixed rather than taken from the camera, so a different field of view shows
  more or less of the same world-fixed sky instead of rescaling it. A row is a screen row of a level view, straight
  across the screen, so it is measured against depth along the view direction on the ground rather than against
  distance. The sky is always drawn at full brightness.
* The sky spans the texture rows with any covered texel; a patch shorter than its texture, as in Doom's `SKY1`, leaves
  transparent rows that are no part of it. Nothing repeats or mirrors beyond its top and bottom edges: there each edge's
  cap colour fills the view (`redlink_render::sky_texture_row` holds the edge row under it). The cap colour is the
  palette entry nearest the average linear colour, at full brightness, of the 24 rows inside the edge, or of half the
  sky if it is shorter, so the view palette and colormap reach the cap as they reach the sky. The
  sky fades linearly into each cap over the 28 rows inside its edge (`SKY_CAP_FADE_ROWS`;
  `redlink_render::sky_cap_weight` is the CPU reference), so the rows of a level view nearest each edge are tinted
  toward its cap. Rows advance without bound toward the zenith and nadir, so a view pitched far up or down shows only
  the cap.
* Options > Display > Stretch Sky (`stretchsky`, off by default) makes the sky exactly as tall as a level view, at any
  field of view and view size (`redlink_render::stretched_sky_row`). The middle of the sky then lies on the horizon
  instead of row 100, so the bottom of the texture, such as the mountains of `SKY1`, sinks below it and shows only where
  a view sees sky that low. A level view has no fade. Pitching the view brings in a cap, and the fade grows with the
  rows of cap in view, up to the same 28 rows (`redlink_render::stretched_sky_fade_rows`).

* Options > Display > Dynamic Sky (`redlink_dynamic_sky`, off by default) is Helion's default sky mode. It
  leaves the scale alone and moves a texture taller than 128 rows down, so its bottom 128 rows lie where a classic sky
  does and the rows above them show higher up (`redlink_render::dynamic_sky_offset`). Off, row 0 is at the top edge of a
  level view whatever the texture's height, so a tall sky's skyline lies below the horizon. Skies up to 128 rows look
  the same either way. Helion also hides the topmost rows of a tall sky under its cap; Redlink shows them all. A
  stretched sky overrides it.

### Skies of their own

A sector that a line [gives a sky](line-specials.md#sky-transfer) shows that texture on all its `F_SKY1` planes and on
the sky that closes above its walls (`SkyProjection::Transferred`). `redlink_render::transferred_sky_texel` is the CPU
reference; the facts are those of MBF's `R_DrawPlanes`:

* The texture's bottom lies 28 rows below the horizon, whatever its height, so Dynamic Sky changes nothing: MBF places
  these skies as that mode does. Stretch Sky stretches them as it does the map's.
* The side's vertical offset moves the texture within the sky's edges, round and round, as in Helion; the caps stay.
  Stretch Sky ignores the offset, which belongs to the other placement, but not the scrolling.
* The side's horizontal offset turns the sky by one column for each 64 texels, which makes for slow rotation.
* Offsets and scrolling come with the sky's vertices, in place of texture coordinates, so sectors that share a texture
  share a material.
* A sky sector without a transfer takes over the sky of the nearest sector connected to it by sky, if that has the
  texture of the map's sky (`spread_map_sky`). Line 271 mirrors the texture from how the map's sky shows it, so maps
  that transfer their own sky to most sectors, but not to all, have seams in the reference and in other ports.

A floor or ceiling that can change its flat during play shows the right texture but without the side's offsets.

### Where sky surfaces are

Sky surfaces write depth, so they hide what lies beyond them. The classic renderer hides geometry behind the sky in some
places and not in others, and Redlink places its sky surfaces to match:

* Between two sectors that both have sky ceilings the original draws no upper texture and leaves the gap to the sky, so
  a low sky ceiling does not by itself cut off a taller structure seen across such a line. Redlink therefore draws the
  sky ceilings of every group of sky sectors connected by two-sided lines at the group's highest ceiling
  (`sky_group_tops`).
* Above a one-sided wall and above a neighbour without sky the original shows sky. Redlink closes that gap, from the
  sector's own ceiling up to the group's height, with a sky surface on the sector's side of the line.
* Across a line between two sky sectors the original clips the view at the other sector's ceiling when their light
  levels differ, because only then does it start a new ceiling plane at that line, and when the opening is closed: the
  other floor at or above this ceiling, or the other ceiling at or below this floor. Otherwise the view stays open.
  Redlink emits a sky surface from the neighbour's ceiling to the group's height in the first two cases and nothing in
  the last.

ID24's `SKYDEFS` can make any other flat a sky, on floors and ceilings, with a texture of its own (`MappedSkies`). While
the scene is built such a plane counts as `F_SKY1`, so all of the above holds for it, too, and next to other skies.
`F_SKY1` itself always shows the map's sky, or the one a line gives the sector.

The lump can also say how a sky texture lies (`SkyLayer`): the row on the horizon, the size of its texels and how fast it
scrolls. That holds wherever the texture is a sky, also as the map's or by a line, and goes before Stretch Sky, Dynamic
Sky and the 28 rows of lines 271 and 272. `redlink_render::defined_sky_texel` is the CPU reference. As above, a sky that
scrolls down moves within its edges, and the caps stay. The frames of an animated sky lie alike, unless they have
definitions of their own.

A sky can have another in front (`SkyFront`), with a placement and speed of its own. The sky behind it shows where the
front one has holes or palette index 0, and above and below it, so the caps are always those of the sky behind. Where a
line moves the sky, both move.

A sky can also be on fire (`redlink_scene::SkyFires`), as in the PlayStation version of Doom. The fire takes the place of
its texture, at the same size, wherever the scene shows that, on walls and in front of another sky, too. It burns with
the level's time, at the interval that the lump gives, but at most one step per tic, and only sends a new picture when it
changed. Its random numbers are its own, so it never changes how the game plays, and saved games leave it out.

The sky texture is the `skytexture` that `UMAPINFO` gives the map (`ResourceStore::map_sky`), if it is mounted. Otherwise
it follows the map name as in the original: `SKY1`–`SKY4` by episode for `ExMy` maps, and `SKY1`, `SKY2` or `SKY3` for
`MAPxx` below 12, below 21 and from 21. When that texture is not mounted, sky ceilings stay empty as before.

Alternatives considered:

* **A separate full-screen sky pass behind the scene**, with sky planes omitted or drawn depth-only. Leaving them out
  exposes distant geometry that the original hides; a depth-only prepass adds a second pipeline and draw ordering for
  the same picture.
* **A sky dome or box.** It gives a plausible sky for free look, but it shows perspective and parallax the original does
  not have.

Limitations: the original cannot look up or down. The caps beyond the sky's edges are a modern-port choice, not classic
behavior; below its bottom edge the original repeats the texture from its top instead. Each cap is one flat colour, so a
view straight up or down shows no texture. Sky groups and the light and height comparisons across sky lines are fixed
when the map loads; a sky ceiling that later rises above its group's highest ceiling is not regrouped, and a light
effect that makes two sky sectors' lights differ or agree does not change the clipping. Sky selection by `MAPINFO`,
Doom II's no-sky-change-within-an-episode quirks and sky floors seen from above have no dedicated handling beyond
the rules stated here.

### Decision: sky edges as in Helion

The caps, their 24-row average as a palette index and the fade inside the edges follow Helion's sky, whose blend covers
the same share of a classic 128-row sky. An earlier version continued the texture mirrored beyond each edge and centred
the fade on the edge; the mirrored rows read as a repetition of the sky and were removed.

### Compatibility status

* **Partial**: classic sky ceilings and floors, and upper spans between sky ceilings.
  * Evidence: renderer tests for the texel mapping, the sky edges, the
    held edges, the cap fades and the stretched sky; scene tests for sky
    texture selection, sky planes, the missing-texture fallback, sky groups
    and the sky surfaces above walls and neighbours. Freedoom 0.13 `freedoom2.wad` `MAP01` was
    rendered offscreen through the repository's shader on lavapipe (Vulkan)
    and inspected by eye, level and looking up; no image is committed.
  * Exclusions: the limitations above and comparison against a reference
    software-renderer image.

## Missing textures on two-sided steps

When a two-sided line omits its lower texture, Doom leaves that part of the screen column open for the higher floor's
visplane. A missing upper texture can expose the lower ceiling in the same way. Redlink draws a quad over the missing
tier and intersects each view ray with the neighboring plane to obtain its world-aligned flat coordinates and lighting
distance. The quad limits coverage to the gap and supplies the depth used for occlusion. The projection follows live
plane heights. It is visible from above the source floor or below the source ceiling. Two sky ceilings keep their
existing sky boundary behavior.

Offscreen checks used Eternal Doom MAP05 over Freedoom 2 at 1024×768 on Mesa llvmpipe (OpenGL). In map coordinates (X,
Y, Z), the lower-tier camera at (796, −1760, −431) faced linedef 2504 along (1, 0, −2.417). The upper-tier camera at
(928, −258, 49) faced linedef 2742 along (0, 1, 3.146). Drawing the projected flats reduced uncovered pixels from
183,340 to zero in the lower view and from 159,547 to one in the upper view. Software-renderer pixel equivalence remains
untested.

A texture name that nothing defines counts as no texture, as in Helion, and the log names it once per map. Maps made for
other ports store colors there for their own line specials, such as `#00FF00E` in `hg.wad` MAP05.

### Any picture on any surface

As ID24 asks, and Helion does for every WAD, floors and ceilings can show wall textures, and walls can show flats. A
surface looks among its own kind first (`mesh/pictures.rs`). On a floor or ceiling, a texture is not cut to a power of
two: it repeats at its full size, one texel for each map unit, counted from the map's origin. `scene.wgsl` takes the size
from the picture. Transparent texels show palette index 0.

A floor or ceiling whose name is neither is not drawn, and the log names it once per map. The original ends the game
there (`R_FlatNumForName`), and Redlink refused the map before.

### Unpegged steps between two skies

Between two sky ceilings, the original (`R_StoreWallRange`) takes the back sector's ceiling for the front one, to draw no
upper wall there. A lower-unpegged step, whose texture is measured down from that same height, therefore hangs from the
back ceiling. Redlink deliberately hangs it from the front ceiling, as on every other step and as Helion does, and has no
compatibility flag for it. UZDoom's hardware renderer follows the original.

The texture sits at another height than in the original when the two ceilings differ by anything but a multiple of its
height. A scan of the map data, not of rendered views, found such steps in Doom II MAP09, MAP14, MAP18 and MAP25,
Freedoom Phase 1 E1M2, E1M7 and E2M1, and Freedoom Phase 2 MAP05 and MAP25. MAP14 lines 239 to 250 (`BIGBRIK2`, 32 units)
and MAP25 line 402 (`STONE6`, 56 units) are good places to look.

### The plane behind the step

With the eye below the step's floor, the original shows the floor behind the step up to the step's foot, so a thin
barrier without textures leaves no trace on the ground. Redlink had nothing to draw there but the step's own floor,
high above, and left a hole shaped like the step. `OpenSteps` (`mesh/planes/open_steps.rs`) now also draws each such
leaf with the floor of the sector on the open side, at that sector's height. Ceilings work alike, upside down. The
height limit `Past` hides the extra plane once the step's own plane has moved level with it. Nothing is drawn above a
step with a sky ceiling: in Eternal Doom MAP12 the ceiling of a room at 192 would cover the open water beside it, whose
sky is at 160. In Eternal Doom MAP31 this closes the hole under the force field of linedefs 2019 and 2021, whose hidden
step stands at 127 over a floor at 0.

Only the outer border of a level area (`mesh/planes/level_areas.rs`) counts. Its winding distinguishes it from a hole
such as a pit in the middle of a room. Width does not decide whether a plane shows. A test barrier 512 units across
left 22,080 pixels uncovered at 320×240 and 66,560 at 640×360 before the width check was removed, and none after.
Sampling 64 views each of Eternal Doom MAP12 and MAP31 gave the same coverage as before the change.

Where several different heights or flats meet an open step at load time, the builder keeps each source edge.
The GPU clips the plane to the angle between the rays from the eye to the edge's ends, so the far edge decides
which flat shows. The masked pass tests the two signed distances, including on frames that record surface IDs.
The endpoints use the vertex slots otherwise reserved for UVs and the texture anchor. The shader derives the
flat's coordinates from world position and its live scroll. Identical heights and flats need no such clipping,
even when several sectors supply them. A later flat change does not rebuild the set of edges.

Hanging the projected flat down from the step's far edge also fills the hole, but shows as a slab in the air from
outside the map. Standing in a pit whose own walls have no texture still shows nothing past them, as in the original.

### Ceiling openings the original never shows

A room's ceiling can have an opening to a much higher ceiling or sky, with no upper texture on any step around it. The
original draws the room's ceiling from behind the far step across the opening, and the higher one would only start above
the highest slope it could look up. Looking up freely in Redlink, the opening showed as a patch hanging in the ceiling.
`CeilingOpenings` (`mesh/planes/ceiling_openings.rs`) finds closed rings of such steps whose rise is at least
`SKY_TOP_SLOPE` times the greatest distance across the ring, and draws the highest ceiling around them across the
opening. `OpenSteps` then leaves the higher ceiling out around it too. The rule looks at rings of lines, not at sectors:
the sky opening in Eternal Doom MAP28 (linedefs 755 to 852) shares sector 197 with a closed tile elsewhere. An opening
with a lower rise or any upper texture stays, and one beside a moving sector is left alone.

### Barriers that hang loose

A two-sided line can stand in a room without closing off a sector, as an invisible barrier does, and name a dummy
sector on its far side. The original draws planes from the edges that face the eye, so a sector without such an edge
never shows. Redlink projected its floor through the line regardless: in Eternal Doom MAP28, linedef 4602 covered the
lift shaft's railing and the room behind it as soon as the eye rose above 64. `faced_sides` now leaves the gap open
when no line joined to it has a side in the far sector that faces the near side. Lines joined to a one-sided wall keep
the projection.

Over 32 views of each of the local maps, both rules leave fewer uncovered pixels in 317 views and more in one.

## Hall of mirrors

Where the map draws nothing, the compatibility flag `hall_of_mirrors` lets the earlier frames show through, as in the
original. A presented surface is not preserved, so `HallOfMirrors` (`hall_of_mirrors.rs`) keeps one texture of the
surface's size. The world is drawn into it without clearing its colour, then copied to the frame before the screen pass,
so the weapon, the HUD and the palette flashes never smear. It starts cleared after a new scene, the automap, or a new
view or surface size, so no other screen shows through. With the flag off the texture does not exist and the world is
drawn straight into the cleared frame. On Vulkan at 1920x1080 the frame rate on Freedoom: Phase 2 MAP01 is the same
either way (443 to 455 frames a second in four runs).

## Deep water

A sector with [deep water](line-specials.md#deep-water) shows other planes than its own, by where the eye is in the
water of the sector it is in (`WaterView`). The original decides that once for the whole view, too (`R_FakeFlat`), and
Helion draws the same three views:

| Eye | Floor | Ceiling | Flats and light |
|---|---|---|---|
| Between the control planes, or no deep water | Control sector's floor | Its ceiling | The sector's own |
| At or below the control sector's floor | The sector's own | Control sector's floor | The control sector's |
| At or above the control sector's ceiling | Control sector's ceiling | The sector's own | The control sector's |

### Decision: one mesh, and live tables that change with the view

The mesh is the same for all three views. Each sector with deep water has a *seen sector* after the map's own ones, and
its sides and leaves point there. So walls, steps without a texture, masked textures, culling and clusters need no rule
of their own. Heights, light, flats and scrolling already come from tables that change during play, and
`MapScene::add_deep_water` fills the rows of the seen sectors for the current view, from the interpolated heights of
the map's planes. When the eye crosses the surface, only those tables change. A map without deep water has no such
rows.

* Every plane of a seen sector counts as one that moves and changes its flat.
* A sky stays at the [highest ceiling of its group](#where-sky-surfaces-are) in the first view. The other two have a
  flat ceiling, so such a sector has both. Two more rows per sector hide one of them (`HeightLimit::Past`).
* Bodies and the player's weapon take the light of the control sector in the last two views
  (`redlink_scene::lighting_sector`), as `R_AddSprites` does. The surface hides what is behind it by depth.

**Deviations:** if the control sector's ceiling is sky, the surface shows its floor flat from below, as in MBF, but MBF
then draws no floor. Below the surface seen from a dry sector, the original already takes the control sector's light;
Redlink does so only in the views above, as Helion does.

### Decision: the colormaps of sectors are rows after the game's

ID24's lines 2075 to 2081 draw sectors in a colormap of their own (see [line specials](line-specials.md#colored-sectors)).
Walls, floors, ceilings and things take that of their own sector, and the weapon that of the player's. It replaces a
colormap of the water, but not those of powers, and the sky keeps the view's.

`SectorColormaps` appends the 32 light rows of each colormap a level names to the lit palettes, once, when the level
loads. A colormap is then the number of its first row, which the shaders add to the light row. The light table ends with
that number for each sector, and a vertex names its entry; a sprite carries the number itself. Maps without such lines
have none of these entries, and vertices are no larger.

A second texture of palette numbers would keep a damage flash from sending these rows again, but costs a lookup more for
every pixel. The busiest known map names 40 colormaps, which are 1.3 megabytes. A table has at most 2,048 rows, the least
that every device can hold, and the log names a colormap that no longer fits. Its sectors stay in the view's.

### Decision: a colormap of the water is another set of palettes

The control line may name colormaps in place of its upper, middle and lower textures: for a view from above, inside and
below the water. The one for the sector and place of the eye then stands in for `COLORMAP` in the whole view, with its
sprites, its sky and the player's weapon (`R_SetupFrame`). `WaterColormaps` lights every `PLAYPAL` palette with each
named colormap when the level loads, and the session sends the lit rows with the palette, as it does for a damage
flash. So the shaders don't know of it, and the light rows, powers and flashes keep working.

Named colormaps are the lumps between `C_START` and `C_END`. Boom brings one more, `WATERMAP`. Redlink makes its own
from `COLORMAP`, with a green tint (`ResourceStore::named_colormap`), unless a WAD has one.

**Deviation:** the tint of `WATERMAP` is Redlink's choice, so it differs from Boom's.

### Compatibility status

* **Implemented**.
  * Evidence: `tests/deep_water.rs` of the mesh covers the planes, flats, light and scrolling of each view, and where
    the eye is; `water_colormaps/tests.rs` of `redlink-scene` covers the colormaps. Pictures of 27 places in nine
    add-on WADs were compared by eye with the version before.

## Plane sectors behind self-referencing linedefs

Eternal Doom MAP28 exposes the void from its start when looking up and off-center. Its missing upper wall tiers already
project the adjacent `CEIL5_1` flat. The gap occurs beyond those tiers, where the classic BSP assigns leaves to sector
948 from linedef 6083. Both sides of that line reference sector 948, whose ceiling at 81 is below the spawn eye at 129.

For a bounded leaf whose linedef-backed segs all refer to the same sector on each side of their respective linedefs,
Redlink checks the nearest sector-changing or one-sided boundaries in four directions from the leaf interior. If the
sides facing the interior all identify the same sector, its floor and ceiling are used for rendering. In MAP28 this
resolves the affected leaves to sector 2, whose black ceiling is at 240. In MAP25, leaves 1636 and 1638 beside the
green-trimmed table used sector 363's 25-unit floor and left an exposed gap above the room's floor. Their render sector
is 751, whose floor at 0 meets the room. The table top is still at 33. Ambiguous boundaries keep the original plane
assignment. Gameplay and masked wall spans continue to use the original sectors.

A scene mesh check used the MAP28 player start at map coordinates `(-32, 635)`. A ray 25° right of the spawn heading and
33° above horizontal previously missed every triangle. With the render-sector fix it hits the ceiling of subsector 5322
at height 240.

## BSP partition and SEG rounding

Classic map SEGs retain the authored linedef and side while referring to integer vertices created by the node builder.
Rounding those split vertices can move a SEG's line slightly away from the authored wall. Plane construction uses the
original linedef for a linedef-backed SEG, oriented by its side, so the wall and plane boundary share the same source
geometry.

BSP partition records can carry the same rounding drift. Redlink indexes linedef-backed SEGs by their rounded endpoint
and canonical undirected SEG direction. It repairs a partition only when that key identifies one authored carrier, the
carrier remains within the supported 1.42-unit rounding tolerance, and its direction agrees with the partition. It
preserves the node's right and left orientation. Ambiguous keys, unsupported fractional coordinates, invalid source
lines and minisegs keep the original partition. This correction is limited to exact, uniquely supported classic Doom
geometry; it does not infer polygons from convex hulls or fill rejected BSP leaves.

The generated seam fixture uses a rounded partition slope of 0.1 and its authored carrier slope of 0.2. With the
source-linedef edge constraint, the unaligned cells cover 95 of 100 map-area units; after the unique carrier snap, they
cover all 100. Separate tests keep ambiguous carriers, minisegs and zero-length support from changing the partition, and
verify that a reversed carrier does not reverse the node's child sides.

## Leaves around a pillar corner

A node builder may stop splitting where a leaf is not convex: a pillar's corner can stand in the leaf, the pillar's
faces being two of its SEGs. The original never notices, because it draws a leaf's planes in front of its SEGs rather
than as a polygon. Clipping the BSP cell by both faces' lines kept only what lies in front of both, so the plane lost
the parts beside the corner and left holes in the floor and sky.

Redlink groups SEGs where one ends at the next one's start and turns left or back. A group bounds the plane by what lies
in front of any of its lines, built as disjoint convex pieces; other SEGs bound it on their own. In Eternal Doom MAP31,
leaf 690 now keeps the floor and sky on both sides of a pillar corner at `(-461, -2348)`. Leaf 901 had a pillar face
filed on the far side of a nearly collinear partition, facing out of its cell, and had shrunk to a sliver; its pillar
corner now restores it. Freedoom 2's plane counts are unchanged.

## Planes out to their walls

The BSP cell and a leaf's walls rarely meet exactly: node builders round split vertices, and a partition may follow a
neighbouring line that bends slightly at a shared vertex. Two rules keep the cell's polygon from leaving thin gaps that
the original, drawing planes outward from its SEGs, never shows:

- A SEG cuts away only what lies behind it. Where neither another SEG of the leaf nor a wall going straight on continues
  from one of its ends, the cut stops at the perpendicular through that end. Its whole line would otherwise shave a
  wedge off the floor: in Eternal Doom MAP28, a 16-unit wall stub tilted 3.5 degrees off its cell's edge cut floor 190
  units away.
- A plane is stretched to the SEG ends lying up to 2 units outside it, where the partition runs in front of the wall.

Sampling points just in front of every SEG and testing them against all planes finds about 20,500 uncovered points over
Freedoom 2 and Eternal Doom MAP01 to MAP32 before these rules, and under 300 after them.

## Parts of a leaf in another sector

A leaf's cell can reach into a sector that none of its SEGs names. The original marks a leaf's planes only in the screen
columns of its own walls, so the plane of the wall behind shows there. In Eternal Doom MAP28, a 1-unit wedge of a
pillar's sector runs 110 units past the end of its wall across another sector's floor. Two kinds of parts take the
sector around them instead of the leaf's:

- The part that none of the leaf's SEGs faces, when that sector differs.
- The part that the leaf's SEGs cut off. It is left out when it lies in the void.

A zero-length partition leaves the same cell to both children. Both can have visible walls. If another leaf below
that partition already covers a whole replacement piece with its own plane of the same sector, the builder drops
the duplicate. A partial overlap keeps the piece so the rest of the floor and ceiling still shows.

The sector around a part is the one that most of 16 rays from its centre meet first. The rays stop at linedefs and pass
self-referencing ones, which can name a sector that isn't there. Taking the sector of the nearest SEG facing the part
instead fails where the way to that SEG slips past the corner of a wall.

Sampled every 16 units over 427 maps, the drawn floor has the height and flat of the sector the linedefs give at 99.99%
of 58 million points. The rest are mostly points on a line and deliberate self-referencing sectors.

## Planes outside the map

A leaf's cell has no walls where the node builder left none, so it can reach past the map into the void: the rock around
the rooms. Nobody sees the planes there from inside, but a camera without clipping sees them float. Over 427 maps they
were 12% of all plane area.

Redlink splits each plane along the one-sided linedefs that run through it and drops the parts in the void: those from
which at least 15 of 16 rays meet no sector first. Strips up to 2 units wide stay. They lie behind a wall and cover the
seam at its foot, where rounded vertices would otherwise let single pixels through.

A one-sided wall is seen only from its front, so from outside the map some rooms still show their floors and far walls,
as in other source ports.

## Edges that surfaces share

Walls run the length of their linedef, while the BSP cuts the planes beside them into leaves, so a corner of one surface
often lies partway along another's edge. Rounding puts the two edges a hair apart, and single pixels between them
stayed uncovered, or showed what lies behind, in every map. `join_seams` (`mesh/seams.rs`) is the last step before
batches are grouped: it merges corners within 1/512 of a unit and splits each level edge at the corners that lie on it.
Sectors can still move, because a new corner follows the same plane as the edge it splits. Masked middle textures keep
their quads. A tolerance of 1/32 folded over thin triangles and opened new gaps.

Over 32 views of each of the local maps, the views with uncovered pixels drop from 5,160 to 613. Most of the rest look
into places where the map has no texture. The largest local scene, SOS_Boom MAP32, grows from 444,000 to 806,000
triangles and takes 0.45 s longer to build; its frame rate did not change measurably on an NVIDIA GeForce RTX 3050 Ti
Laptop GPU at 1080p. Eternal Doom MAP28 fell from about 960 to 940 frames per second.

## Planes around free-standing lines

Maps hang fake force fields on lines that touch no wall and name only dummy sectors, never the room they stand in. Their
leaves take a dummy sector's planes: a floor above the eye, or a ceiling that moves far away when the field is switched
off. The original marks such a plane only from the side its SEG faces and where the eye can see it. Elsewhere the planes
of the room's walls behind show, and Redlink left a hole.

Redlink groups lines that share vertices. A group without one-sided lines that doesn't name the sector around it is free
standing. Rays to the nearest lines outside the group find that sector; self-referencing lines don't count. Its leaves
also draw the surrounding sector's floor where it lies below their own, and its ceiling where it lies above, or at the
same height when either sector can move. The depth buffer then picks the plane the eye sees. A surrounding plane that
starts in front of a leaf's own is left out, so it never covers a pit.

Limitation: from the side a dummy SEG faces, the original shows a moved dummy ceiling; Redlink shows the room's.

## Masked middle textures

A middle texture on a two-sided line (grates, railings, fences, windows) is drawn by the classic renderer once, without
vertical tiling, in the line's opening: between the higher of the two floors and the lower of the two ceilings. It hangs
from the lower ceiling, or stands on the higher floor when the line is lower-unpegged; the side's vertical offset moves
it and the opening clips it. It tiles horizontally like any wall and is lit like a wall by the sector its side faces.
Each side draws its own texture, visible from that side.

The opening clips only where the original marks a plane (`markfloor`, `markceiling` in `R_StoreWallRange`): a floor or
ceiling with the same height, flat, light and borrowed light on both sides does not clip, unless the opening is closed.
A self-referencing sector's texture therefore hangs its full height outside the sector, which maps use for fake force
fields: a sector 1 unit tall whose lines carry a lower-unpegged texture offset down below its floor, switched off by
moving the floor away. Beside a real floor or ceiling, the part beyond it stays hidden behind that plane in the depth
buffer, where the original would draw it over the plane.

The higher floor clips only where the side facing the viewer draws a lower wall, and the lower ceiling only where it
draws an upper wall (`R_RenderSegLoop`). A side without a lower wall is clipped by its own sector's floor instead,
and a side without an upper wall by its own ceiling, unless the opening is closed. Eternal Doom MAP28 builds a force
field this way: line 5587 joins a sector spanning 8 to 104 with one whose floor is at 103, and its lower-unpegged
texture, offset 95 units down, stands on the lower floor. Raising both floors closes the opening and removes the field.

The own planes clip only where the original marks them (`R_StoreWallRange`): the floor while the eye is above it, and
the ceiling while the eye is below it or when it is sky. The shader decides this per frame from the eye height, so a
built quad spans the texture's widest extent. MAP28 also hangs fields from sectors one unit tall: line 1426's side
faces a sector spanning -24 to -23, so from the room above that ceiling the field stands its full height.

### Decision: an opening-relative vertex form

The texture's edges depend on four planes of two sectors, so they cannot follow one plane with one limit like other wall
vertices. A masked vertex instead names both sectors, the placing rule, the offset of the texture's top and the texture
height (`MaskedEdge`), and the vertex shader derives the height and vertical texture coordinate from the live plane
table. A door or a lift beside a fence therefore needs no geometry rebuild, and a closed opening collapses the texture.
`SceneVertex::resolve` is the CPU reference. The GPU form reuses the existing plane and anchor slots, so the vertex size
is unchanged.

Transparent texels are discarded in the fragment shader, which also keeps them out of the depth buffer; no sorting is
needed because texels are either opaque or absent. A texture used both as a middle texture and as a solid wall becomes
two materials (`SceneMaterialKind::MaskedWall` and `Wall`); the solid one shows palette index 0 for transparent texels.
Only cut-out materials with a transparent texel use the discarding pipeline,
and they are drawn after the opaque ones: a shader that may discard stops the GPU from rejecting hidden fragments before
shading them.

Alternative considered: resolving the edges once at load time. That is simpler but wrong as soon as either sector moves.

Masked middles that overlap in one plane would fight in the depth buffer. The original draws masked middles far to near
in BSP order, so the one whose leaf it visits first from in front of them ends up on top. Redlink ranks each overlapping
pair at load time by the original's visiting order from a point 16 units in front of the overlap, and moves each middle
1/16 unit toward its front for every middle it beats. The partition separating two such leaves lies along their plane,
since one crossing it would split their spans apart, so the order is the same from wherever both can be seen. In
Eternal Doom MAP28, a switch on a self-referencing line drawn over a wall's middle texture shows whole.

At a zero-length partition, Doom's `R_PointOnSide` always selects the right child first. For both masked middles and
translucent walls, the right child therefore draws last, over the left child, regardless of the viewer's position.

Limitations: classic textures built from several overlapping patches cannot be used as masked middle textures in the
original (they draw garbage); Redlink draws the composed texture.

### Translucency

A material or a sprite with a `translucency` is mixed with what lies behind it, by a blending pipeline: it gives the share
of the material or sprite and that of what lies behind it. Both are drawn after the solid
scene and its solid sprites, tested against the depth buffer without writing it, so sprites show through them and cover
them as they stand. They write no surface IDs either: the automap gets what lies behind them.

Things are translucent by Boom's `TRANSLUCENT` flag, and single frames by ID24's `Tranmap`, which goes before it.
`WorldThingSprites` measures the tables once. A weapon in hand is drawn on the screen, over everything else, by a
pipeline of its own that takes the same shares.

Lines made [translucent](line-specials.md#translucent-lines) have such a material
(`SceneMaterialKind::TranslucentWall`). Their middle textures are cut where the BSP cuts the line, into the segs the
original draws, and each part has a batch of its own.

They must be drawn far to near. `BlendOrder` keeps the partitions of the map's BSP that separate leaves with translucent
batches and walks them from the camera each frame, which gives the original's order (`R_RenderBSPNode`, `R_DrawMasked`).
Sorting by distance fails where a long wall passes a short one. A scene without translucent batches does no work.
Translucent sprites take their places in the same walk, by the leaf they stand in. There they come after its walls, which
all face into the leaf, and among each other by distance.
They are culled on the CPU even where the GPU culls the rest, as each is drawn by itself in an order that changes.

Limitations:

* Boom looks mixed colors up in a palette table; Redlink mixes true colors, on most systems in linear light, where a
  bright background shows through more.
* The spectre's fuzz is drawn after them, so behind a translucent surface it darkens that, too.

### Compatibility status

* **Partial**: classic masked middle textures.
  * Evidence: scene tests for placement from the ceiling and from the floor,
    offset clipping, stepped openings, live planes and collapse; renderer
    tests for the packed form. Freedoom 0.13 `E1M1` and `freedoom2.wad`
    `MAP01` fences and railings were rendered offscreen through the
    repository's shader on lavapipe (Vulkan) and inspected by eye; no image
    is committed.
  * Exclusions: the limitations above and comparison against a reference
    software-renderer image.

## Texture and flat animation

Classic Doom animates a fixed list of flats (nukage, water, lava, blood, slime, `RROCK05`–`RROCK08`) and wall textures
(blood and slime falls, fire walls, waterfalls and others). Each entry names a first and a last member; the animation is
every flat or texture defined between them, in lump order for flats and `TEXTURE1`/`TEXTURE2` order for textures,
whatever the names in between. A frame lasts 8 tics. Each member shows the members in turn starting from its own
position, so adjacent members stay one frame apart, and the phase counts from the classic number of the range's first
member: a texture's position among all definitions, or a flat's count of lumps since `F_START`.

Boom moved the list into an `ANIMATED` lump, with a frame time per range. Under a compatibility profile that reads it
(`has_texture_definition_lumps`, Boom and later), a mounted `ANIMATED` lump replaces the built-in list completely, as in
Boom, whose own lump repeats the classic entries; without the lump, or under an older profile, the classic list applies.
Both arrive at the scene builder as one table (`TextureRules`).

### Decision: per-batch material selection

Geometry never changes for an animation. The scene builder adds every member of a range that the map uses to the scene's
materials, so all frames are uploaded once, and records the range (`SceneAnimation`). Each frame the application asks
`MapScene::batch_materials` which material every batch shows at the current level time and, when the answer changed,
hands the table to the renderer, which binds that material for the batch. Level time is the movers' fixed-step time, so
animation is independent of frame rate and stops where the simulation stops.

Alternative considered: texture arrays with a per-vertex layer. That removes the per-batch table but needs equal-sized
layers or atlas packing, which classic textures do not offer, and it is unnecessary at 35/8 changes a second.

### Compatibility status

* **Partial**: the classic animated flats and wall textures.
  * Evidence: scene tests for range discovery, frame timing, per-member
    offsets and the phase from the first member's number; resource tests for
    range lookup and classic flat numbers.
    Every Freedoom 0.13 map was built headlessly: 67 of 68 maps use at least
    one range, and advancing one frame changes the material of thousands of
    batches without an out-of-range material.
    * Exclusions: visual comparison of an animating view; only still frames were inspected.
* **Partial**: Boom's `ANIMATED` lump.
  * Evidence: resource tests for decoding and malformed lumps; scene tests
    for per-range frame times and for the lump replacing the classic list
    only under Boom rules. Building the 32 maps of Ancient Aliens v1.2
    headlessly with its lump found 364 animated ranges in use over all 32
    maps, against 38 over 19 maps with the classic list.
  * Exclusions: the hint bits later tools store in a range's kind, which
    are read only as "wall texture", and the same exclusions as the classic
    list.

## Switch textures

Classic switches come in pairs: `SW1X` is the released look and `SW2X` the pressed look, for a fixed list of 40 names.
When a switch special starts something, the classic engine exchanges the switch texture on the line's front side. It
walks its list and, for each entry, tests the top, middle and bottom texture in that order; the first hit changes and
nothing else does. A repeatable switch changes back after 35 tics; a one-shot switch stays. A press during that second
exchanges the texture again without starting a second timer.

The scene builder marks that one surface as the line's switch surface (`SceneSwitch`), gives it a batch of its own and
adds its other texture to the scene's materials. `SectorMovers` keeps which lines are exchanged and runs the change back
in its fixed steps; `MapScene::batch_materials` shows the other material on the batch of every exchanged line. This uses
the same per-batch material selection as texture animation, so a press uploads no geometry.

Boom moved the list into a `SWITCHES` lump of arbitrary name pairs. It is applied under the same rule as `ANIMATED`: a
mounted lump replaces the built-in list under a profile that reads it.

Redlink accepts every listed pair whose two textures exist, where the original limits the list by game version. A switch
surface exists only when the part is drawn and both textures are mounted. The part is chosen once, when the scene is
built, from the textures the map starts with; the original chooses again at every press, which differs only for a side
that carries both looks of one pair on different parts.

### Compatibility status

* **Partial**: classic switch textures, on switches that are used or shot. * Evidence: scene tests for part selection,
  batch isolation, the switch surface and the shown material; mover tests for one-shot and repeatable switches, a press
  during the second, switches without effect and manual doors. Building every Freedoom 0.13 map headlessly found 880
  switch surfaces, each a single-quad batch of a switch texture whose other texture is shown when its line is reported
  exchanged.
* **Partial**: Boom's `SWITCHES` lump.
  * Evidence: resource tests for decoding and malformed lumps; scene tests
    for pairs without the classic naming and for the lump replacing the
    classic list only under Boom rules. Building the 32 maps of Ancient
    Aliens v1.2 headlessly with its lump found 505 switch surfaces, against
    23 with the classic list.
    * Exclusions: Most of those surfaces belong to Boom specials that do not run, so pressing
    them changes nothing yet.

## Scrolling textures

Walls, floors and ceilings scroll by a table of offsets, beside the tables of plane heights and sector lights. Startup
asks the engine which surfaces can scroll (`scrolling_surfaces`) and gives each one an entry, which its vertices refer
to together with the texture's width; everything else refers to an entry that stays zero. Each frame,
`redlink_scene::texture_scrolls` adds up the offsets of the scrollers of each surface, interpolated between steps, and
`Renderer::set_texture_scrolls` uploads them if they changed. The table holds whole 256ths of a texel, so a texture
scrolls as smoothly after hours as at the start.

The vertex shader wraps an offset to the size of the texture before adding it to the texture coordinates. Two surfaces
need more:

* A masked middle texture hangs only once, so scrolling up or down moves the texture itself, out of its opening in the
  end, as changing the row offset does in `R_RenderMaskedSegRange`. Its batches are not culled by height.
* A flat projected onto a wall takes the offsets of the plane it shows.

The table also places the flats that [ID24's lines](line-specials.md#shifted-and-turned-flats) shift or turn
(`SurfaceTraits::placed`). Such a plane has an entry with an angle, even if it never scrolls. The shader turns the place
on the map, and the offset it adds is already turned when the table is written, so a turned flat scrolls as exactly as
any other. Deep water copies the whole entry of the plane it shows.

Doom's line 48 uses the same table. On WebGL2, which has no storage buffers in the vertex stage, a uniform buffer holds
the table, with room for 1,023 surfaces that scroll or are placed.

## Floor flat transfers

Floor transfers keep the live flat name in the engine sector. The mesh groups affected floor polygons by sector so a
material change also reaches its other subsectors without changing unrelated floors. Candidate flats come from the map's
original floor names, and their animations are registered before scene upload. The app supplies current flat names
during material selection, so changing a floor does not rebuild vertices or indices. A sky material selects sky
projection independently of the floor mesh, so a transfer can change between sky and ordinary flat shading.
