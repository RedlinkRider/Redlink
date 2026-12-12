# Visibility and culling architecture

How Redlink decides which map geometry a frame submits to the GPU. Automap line mapping, which samples surfaces already
drawn, is covered in [Line mapping](automap.md#line-mapping).

## Current state

* The scene builder (`crates/render/src/scene/mesh/grouping.rs`) splits each material batch into clusters by 1,024-unit
  map cell.
* Each frame every cluster is tested (on the GPU when supported, otherwise on the CPU)'s bounds against the view frustum and merges visible neighbours into one draw
  (`crates/render/src/scene/culling.rs`). A cluster's vertical bounds follow the live heights of the planes its vertices
  use (`crates/render/src/scene/culling/heights.rs`).
* World sprites are tested against the view frustum separately, also on the CPU.
* Nothing yet skips geometry or sprites hidden behind walls.

## Requirements

* Culling MUST be conservative: a culled visible surface is a hole.
* Bounds and occluders follow the live, interpolated plane heights. A door that opens must not reveal its room a frame
  late.
* Only fully opaque surfaces may occlude; sky, masked middle textures and transparent texels may not.
* WAD nodes are untrusted: they may be missing, cyclic, very deep or badly rounded. Unusable nodes fall back to frustum
  culling.
* Culling works on every backend, including WebGL2, and never changes gameplay state.

## Measurements

Comatose.wad MAP01 (about 359,000 triangles), release build, Vulkan, RTX 3050 Ti, 1920x1080, one run of `redlink dev
frame-stats` whose view the mouse also moved:

| Part of the frame | Mean ms |
|---|---|
| Whole frame | 3.2 |
| World sprite preparation, CPU | 1.2–1.65 |
| Main pass, GPU | 0.31–0.35 |
| Culling and draw recording, CPU | 0.11–0.15 |

The occlusion probe found 57–97% of the indices in the frustum hidden behind walls. On Freedoom and Doom shareware maps
it found 2–99.9%, but there the main pass varied by only about 0.15 ms between views (Intel UHD Tiger Lake GT1).

## Decision

Clusters are culled against the view frustum, on the GPU where the device supports indirect multi-draw counts and on the
CPU otherwise. Occlusion culling was tried behind developer switches and removed: it was slower than frustum culling on
the IWAD maps measured, and on Comatose MAP01 the main pass and culling leave less to save than sprite preparation costs.
Neither was timed on maps that large.

The next step is a front-to-back walk of the WAD's BSP on the CPU that tracks the view angles solid walls already cover,
as the original does. Its first use is skipping hidden sprites. The steps are in the [TODO](../TODO.md).
