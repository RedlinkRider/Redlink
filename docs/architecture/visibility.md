# Visibility and culling architecture

How Redlink decides which map geometry a frame submits to the GPU. Automap line mapping, which samples surfaces already
drawn, is covered in [Line mapping](automap.md#line-mapping).

## Current state

* The scene builder (`crates/render/src/scene/mesh/grouping.rs`) splits each material batch into clusters by 1,024-unit
  map cell.
* Each frame every cluster's bounds are tested against the view frustum: on the GPU
  (`crates/render/src/scene/gpu_culling.rs`) where the device supports indirect multi-draw counts, except on Intel Tiger Lake GT1 over Vulkan. The CPU path runs otherwise
  (`crates/render/src/scene/culling/mod.rs`), which merges visible neighbours into one draw. A cluster's vertical bounds
  follow the live heights of the planes its vertices use (`crates/render/src/scene/culling/heights.rs`).
* World sprites are tested on the CPU (`crates/scene/src/sprites/mod.rs`). Things that never move are first tested by
  256-unit map cell and monsters by position, both against the view as seen from above. Only the rest get their picture,
  light and an exact test.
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

Sprite preparation alone, at 200 random thing positions and headings per map, without a window, median ms:

| Map | Every thing tested | BSP walk | View from above |
|---|---|---|---|
| Comatose.wad MAP01 | 0.96 | 0.75 | 0.33 |
| nuts.wad MAP01 | 0.96 | 0.75 | 0.32 |
| SOS_Boom.wad MAP32 | 0.30 | 0.31 | 0.09 |
| FrozenT.wad MAP01 | 0.12 | 0.15 | 0.04 |

Culling on the GPU against culling on the CPU, whole frame without a window, things or HUD, at 1280x720, from random
thing positions. Median ms, as the range over three runs (RTX 3050 Ti) or two (Intel UHD Tiger Lake GT1):

| Map | RTX, GPU | RTX, CPU | Intel, GPU | Intel, CPU |
|---|---|---|---|---|
| Comatose.wad MAP01 | 1.69–1.87 | 1.57–1.72 | 12.3–12.6 | 9.3–10.3 |
| nuts.wad MAP01 | 1.33–1.39 | 1.24–1.35 | not run | not run |
| SOS_Boom.wad MAP32 | 1.89–1.93 | 1.66–1.82 | 8.4–12.9 | 6.1–9.5 |
| FrozenT.wad MAP01 | 1.73–2.00 | 1.63–1.71 | 8.2–8.3 | 7.6 |

Culling on the CPU was the faster of the two on every map, most clearly on the Intel GPU. The owner keeps both.

A release build at 1280x720 also measured 32 fixed Comatose MAP01 views using Vulkan. On Intel UHD Tiger Lake GT1 the main pass took about 1.66 ms per view with CPU culling and 2.03 ms with GPU culling. On RTX 3050 Ti, warmed CPU runs took about 0.30 ms and GPU runs about 0.36 ms. GPU culling reduced CPU draw recording time. These main-pass timings exclude the compute pass and screenshot readback. A trial that stably compacted and merged visible ranges produced matching pixels but left the main-pass gap essentially unchanged. The cost of indirect submission remains a subject for measurement.

## Decision

Clusters are culled against the view frustum on the GPU where the device supports indirect multi-draw counts, except
that Intel Tiger Lake GT1 over Vulkan uses the CPU. Other devices without indirect counts also use the CPU. Occlusion culling was tried behind developer switches and removed: it was slower than frustum culling on
the IWAD maps measured, and on Comatose MAP01 the main pass and culling leave less to save than sprite preparation costs.
Neither was timed on maps that large.

A front-to-back walk of the WAD's BSP that skips sprites behind solid walls, as the original does, was also tried and
dropped. It drew the same picture once it accounted for steps without textures, which sight passes over and under, but
finding the walls cost more than the sprites it saved. The view from above is simpler and faster.
