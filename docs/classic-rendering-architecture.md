# Classic scene rendering

This document records how Redlink reproduces the look of classic Doom's
software renderer on a GPU: what is drawn from the original data, which
decisions were taken, and what is still missing. It complements
[Platform and rendering architecture](platform-rendering-architecture.md),
which owns windows, GPU access and presentation.

## Sector lighting

### Decision: palette indices and the COLORMAP on the GPU

Classic Doom never darkens colours arithmetically. A surface is drawn through
one of the 32 light rows of the `COLORMAP` lump, which remaps every palette
index to the index of a darker colour chosen by the artists. Redlink keeps that
model. Materials are uploaded as palette indices with a coverage byte
(`Rg8Unorm`, nearest filtering), the application composes a lit palette
texture (256 palette colours by one row per colormap), and the fragment
shader picks the row and looks the colour up. The result is the original
palette and its banding, not an interpolation.

The row follows the classic tables:

* A sector light level becomes one of 16 light steps (`level >> 4`); each step
  starts four rows darker than the next.
* A wall along the map X axis is one step darker and a wall along the Y axis
  one step brighter, as in the original.
* Nearby surfaces are brighter. Walls and planes use the two classic tables
  (`scalelight` and `zlight`) for an unscaled 320-pixel-wide view, expressed as
  functions of the distance along the view direction, so shading does not
  change with window size or field of view.

`redlink_render::classic_colormap_row` is the CPU reference for the shader. Its
unit test rebuilds both original tables with their fixed-point steps and
compares every light step at several depths.

The light level of every sector is a storage-buffer table read in the vertex
stage, like plane heights, and each vertex names its sector and surface kind.
A wall is lit by the sector its side faces. Light changes therefore need one
small buffer write and no vertex upload.

Alternatives considered:

* **Multiply RGB textures by a brightness factor.** This keeps RGBA materials
  and is the usual hardware approach, but it yields colours outside the
  palette and loses the hand-tuned darkening ramps that define the classic
  look.
* **Bake the row or light level into vertices.** This avoids the table but
  requires a vertex re-upload for every flickering or glowing sector.

Limitations: the weapon-flash light bonus and the invulnerability and
radiation-suit palettes are not applied. Light is constant across a surface in
depth bands exactly as in the original, so there is no smooth falloff. A
resource set without `COLORMAP` cannot start a map.

### Compatibility status

* **Partial**: sector light levels on walls and planes, including sectors
  whose light an effect animates (see
  [Line specials and sector movers](sector-movers-architecture.md)); a
  changed light table is uploaded once per frame.
  * Evidence: the table test above; scene tests for the sector and surface
    kind of walls and planes. Freedoom 0.13 `E1M1` was rendered offscreen
    through the repository's shader on lavapipe (Vulkan) and inspected by eye
    for banding, wall contrast and darker sectors; no image is committed.
  * Exclusions: the limitations listed above, comparison against a
    reference software-renderer image, and light effects in `--noclip`
    mode, which runs no simulation.
