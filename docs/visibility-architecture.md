# Visibility and culling architecture

TODO: this document may be cut for "decaying" data later on.

This document covers how Redlink decides which map geometry a frame submits
to the GPU. It does not cover automap line mapping, which samples surfaces
the GPU has already drawn (see
[Line mapping](automap-architecture.md#line-mapping)), or gameplay sight
checks, which are not implemented yet.

## Current state

* The scene builder (`redlink-render`, `crates/render/src/scene/mesh/grouping.rs`)
  splits each material batch into clusters by 1,024-unit map cell, ordered
  along a Z-order curve. Redlink builds these cells itself; they do not use
  WAD nodes.
* Each frame the renderer tests every cluster's bounds against the view
  frustum and merges visible neighbours into one draw
  (`crates/render/src/scene/culling.rs`). Each cluster's vertical extent is
  the lowest to highest live height of the planes its vertices follow, as
  the scene shader computes heights: a vertex's plane, its limit plane and,
  for a masked middle edge, both sectors' ceilings. When plane heights
  change, only clusters following a changed plane are bounded again
  (`crates/render/src/scene/culling/heights.rs`).
* With the developer-only `--dev-gpu-culling` option, on devices with compute
  shaders and indirect execution, a compute pass makes the same frustum test
  instead and writes indirect draws, which each batch draws with one
  multi-draw call. Where the device takes draw counts from a buffer, the
  pass packs each batch's visible draws together and counts them; otherwise
  each cluster keeps a draw, empty when out of view
  (`crates/render/src/scene/gpu_culling.rs`). It is off by default.
* World sprites are culled separately against the camera frustum on the CPU.
* There is no occlusion culling. Geometry hidden behind walls is drawn and
  rejected by the depth test.
* WAD nodes are read for plane reconstruction
  (`crates/render/src/scene/mesh/geometry.rs`). The engine has a
  front-to-back leaf ordering over them (`crates/engine/src/level/bsp.rs`)
  that nothing calls yet. The REJECT lump is not decoded.

Measurements and their conditions are recorded in
[GPU pass timing](platform-rendering-architecture.md#gpu-pass-timing).

## Requirements

### Workloads

| Map | Triangles | Clusters | Main pass ms | Not scaling with pixels |
|---|---|---|---|---|
| Freedoom 2 MAP12 | 28,124 | 1,472 | 0.92 | not measured |

The recorded pass times are measurements from one Intel UHD Tiger Lake GT1
system, not a general performance claim. Redlink must scale beyond the
geometry sizes covered by ordinary IWAD maps.

What the measurements imply:

* The remaining IWAD measurements show limited frame-to-frame variation in
  the main pass. The cost and benefit of culling depend on scene geometry and
  view; use the repeatable workload suite before drawing broader conclusions.

### Correctness

* Culling MUST be conservative. Any surface that would contribute a visible
  pixel must be drawn: a culled visible surface is a hole, which is a
  `v1.0.0` blocker.
* Sector planes move every tic and are interpolated between tics. A door
  that opens reveals geometry. Bounds and occluders must stay conservative
  across both interpolation endpoints. Newly revealed geometry should not
  appear a frame late; a method with a frame of latency must show how it
  avoids that.
* Only fully opaque surfaces may occlude. Sky surfaces, masked middle
  textures, and materials with transparent texels must not hide what is
  behind them.
* Culling changes which surfaces automap sampling can see. Conservative
  culling keeps that sampling correct, because only hidden surfaces are
  skipped.

### Input data

* WAD nodes are untrusted. They may be missing (a single-subsector map),
  cyclic, very deep, or rounded so that partitions miss their segs.
  Extended node formats can collapse leaves to zero area.
* Future formats (UDMF without nodes, GL nodes, polyobjects, 3D floors,
  portals, slopes) change what a convex leaf is and what occludes.

### Platforms and cost

* Per-frame CPU work must not be proportional to the whole map when only a
  visible part matters.
* GPU-to-CPU readback must be asynchronous and must not stall the frame.
* The browser build may fall back to WebGL2, which lacks compute shaders
  and indirect draws. It must keep working with at least frustum culling.
* Each graphics backend needs its own capability check before a GPU-driven
  path is enabled (see
  [Renderer backend support](engineering-standards.md#renderer-backend-support)).
  GPU timestamps are unavailable on the GL backend, so GL measurements need
  another method.
* Classic Doom limits (visplanes, drawsegs, solidsegs) are not targets.

### Ownership

* Culling is a rendering optimization. It must not change gameplay state,
  and gameplay must not depend on what the renderer culled.
* Future gameplay sight checks (classic Doom uses REJECT and a BSP line
  trace) are an engine concern with their own correctness rules. They may
  share map data with rendering but not the renderer's culling results.

### Not yet measured

* Maps with more geometry than the measured IWAD scenes.
* Most IWAD maps in the `v1.0.0` scope; several are measured below.

### Measured occlusion

Measured with `--frame-stats --frame-stats-turn` and its occlusion probe
(see [Command-line architecture](command-line-architecture.md)): eight
views 45 degrees apart from each map's start, release build, Vulkan, Intel
UHD Tiger Lake GT1, fixed 1600x900 surface, one run per map. "Hidden" is
the share of frustum-visible indices in clusters with no visible sample;
"needed" is the share of the map's indices still drawn if those clusters
were rejected.

| Map | Triangles | Clusters | Frustum draws | Hidden | Needed | Main pass ms |
|---|---|---|---|---|---|---|
| Freedoom 2 MAP12 | 29,876 | 1,483 | 18.5–72.6% | 87.6–99.9% | 0.0–9.0% | 0.56–0.83 |
| Freedoom 1 E1M1 | 5,926 | 440 | 4.7–95.0% | 2.2–90.6% | 3.5–14.6% | 0.58–0.84 |
| Doom shareware E1M1 | 2,044 | 158 | 12.5–76.7% | 47.6–94.2% | 2.6–22.1% | 0.46–0.60 |

On the measured IWAD maps the main pass varies by about 0.15 ms between
views, so occlusion culling has little to gain there, and its own cost
decides whether it pays off.

CPU culling and draw recording took 0.004–0.09 ms per frame across these
views, with 10–395 draws. CPU submission is not the bottleneck.

The probe compares exact depth and relies on the scene's invariant vertex
position. Its usefulness and cost need evaluation on controlled,
representative scenes before selecting a default culling path.

## Alternatives

Frustum culling over the renderer's map-cell clusters stays in every
option: it is measured, needs no WAD nodes and works on every backend. The
options below differ in how they reject geometry hidden behind walls.

### WAD nodes with a CPU front-to-back walk

Walk the loaded BSP from the camera, nearest leaf first, and track which
screen angles one-sided walls and closed openings already cover, as the
classic renderer's seg clipper does. Leaves whose segs fall entirely in
covered angles are hidden.

* Exact for 2.5D Doom geometry at the current plane heights, so doors are
  handled without a frame of latency. Testable headlessly, and works on
  WebGL2.
* The nodes are already loaded, and the engine already orders leaves front
  to back.
* CPU time per frame grows with the leaves walked. Open vistas on large maps
  walk most of the map.
* Depends on node quality. Missing or unusable nodes need a fallback to
  frustum-only culling, or a Redlink node builder.
* The result is a set of visible leaves, but draws are grouped by material
  and map cell. Either a cluster is drawn when any of its leaves is visible,
  which is coarse, or geometry is regrouped by leaf, which adds draws.
* Slopes, 3D floors and portals each need their own occlusion rules.

### Redlink-built spatial structures

* **Portal graph.** Connect leaves or sectors through two-sided lines and
  flood from the camera's leaf, narrowing the view through each opening.
  Its costs resemble the BSP walk's. Convex cells still come from the
  reconstructed BSP leaves, so it does not remove the node dependency by
  itself.
* **Redlink node builder.** Build an engine-owned BSP at load. This removes
  the dependency on WAD node quality and serves UDMF maps without nodes, but
  it is a large subsystem. Its load time on larger scenes is unmeasured, and
  the `v1.0.0` IWADs do not need it.

### GPU hierarchical-depth occlusion

Build a depth pyramid from visible geometry, test cluster bounds against it
in a compute pass, and draw the survivors with indirect draws. A second
phase in the same frame tests and draws clusters the first phase rejected
against the new depth, so newly revealed geometry is not a frame late.

* Independent of WAD nodes and of map format. Any geometry with bounds can
  be culled, including future 3D floors and portals.
* The per-cluster test runs on the GPU, in line with
  [Performance](engineering-standards.md#performance). CPU submission no
  longer tests every cluster.
* Needs compute and indirect draws. WebGL2 keeps frustum-only culling, and
  each other backend needs a capability check.
* Materials are bound per draw, so each material still needs its own
  indirect draw unless materials become addressable across draws.
* Occlusion is only as fine as the clusters. A 1,024-unit cell is often
  partly visible, and every cluster currently spans the whole map's height
  range, which few walls can hide. Clusters need their own live vertical
  bounds first.
* The pyramid and the second phase cost GPU time on every frame, including
  small maps where geometry is cheap.

### Precomputed visibility

* **REJECT.** A sector-to-sector table for monster sight. Node builders
  often leave it empty or approximate, and sector pairs are too coarse for
  rendering. It is not a rendering input.
* **Load-time cluster PVS.** Expensive to compute at large scale, and
  conservative wherever doors can open. Not pursued.

### Summary

| Option | Node dependency | Per-frame cost | WebGL2 | Door latency | Future geometry |
|---|---|---|---|---|---|
| WAD nodes, CPU walk | yes | CPU, visible leaves | yes | none | per-feature rules |
| Portal graph | via leaves | CPU, visible cells | yes | none | per-feature rules |
| Redlink node builder | none | as the CPU walk | yes | none | per-feature rules |
| GPU hierarchical depth | none | GPU, all clusters | frustum only | none with two phases | bounds only |
| Precomputed visibility | varies | lookup | yes | conservative | poor |

Tighter per-cluster vertical bounds help every option, and frustum culling
too. How much geometry is occluded from typical views (see
[Not yet measured](#not-yet-measured)) bounds the gain of all of them.

## Decision

The initial approach keeps frustum culling over map-cell clusters and
pursues GPU hierarchical-depth occlusion over the same clusters, gated by
measurement. The owner chose this over a CPU walk of the WAD nodes because
it does not depend on node quality or map format and moves per-cluster work
to the GPU. This is a direction, not an implemented or measured result.

Order of work, each step measured before the next:

1. Measure how much geometry is occluded from typical views of large maps,
   and the CPU time of cluster culling and draw submission. If little is
   occluded, stop here and record why.
2. Give each cluster its own live vertical bounds, so that walls can hide
   it. Measure the change to frustum culling alone.
3. Add the two-phase GPU occlusion pass with indirect draws, on backends
   whose capabilities are verified. Compare main pass and frame time with
   frustum-only culling on large and IWAD-sized maps.

Revisit the CPU BSP walk if the GPU pass costs more than it saves on
IWAD-sized maps, or if cluster granularity hides too little. Revisit
clusters themselves if their size limits occlusion.

### Ownership and dependency boundaries

* `redlink-render` owns clusters, their bounds, the depth pyramid,
  occlusion tests and draw submission. It builds clusters from the decoded
  map and the scene; it does not depend on `redlink-engine`.
* Live plane heights reach the renderer as they do now, from the
  application. Culling reads them and never changes them.
* Culling results stay inside the renderer. No culling result is read back
  to the CPU for gameplay or the automap. Automap line mapping keeps its
  own surface sampling, which sees only what culling kept.
* WAD nodes stay decoded by `redlink-resources`. The renderer uses them for
  plane reconstruction, not for culling. The engine keeps its leaf ordering
  for future uses such as gameplay sight checks, which own their own
  correctness rules and never use render culling.
* Backends without compute or indirect draws, including WebGL2, use
  frustum culling only. The renderer selects the path from verified device
  capabilities, not from the backend's name.
