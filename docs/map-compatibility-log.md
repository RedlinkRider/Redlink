# Map compatibility log

*Note: delete this file once its content becomes outdated.*

This log records malformed map data, parser limitations and map-geometry
interpretation failures found during development. Keep an entry even after the
problem is fixed so later parser, resource and engine changes retain the reason
for the recovery policy and its regression coverage.

Do not commit proprietary map data. Prefer generated regression inputs and
record only the minimum identifying metadata needed to reproduce a problem with
a contributor-supplied WAD.

## Findings

### 2026-11-29 — Ancient Aliens v1.2 MAP29 malformed BLOCKMAP

- Source combination: `freedoom2.wad` with `aaliens_v1_2.wad` mounted as a PWAD.
- Symptom: block 27570 references linedef 41944 although MAP29 contains 23286
  linedefs, causing strict map assembly to fail before rendering.
- Interpretation: `BLOCKMAP` is optional acceleration data and is not consumed
  by the current renderer; its failure must not invalidate otherwise sound map
  geometry.
- Recovery: map assembly remains strict by default. Redlink retries lenient
  assembly only after a blockmap-specific failure and accepts the result only
  when every recovery warning is also blockmap-specific. The malformed
  blockmap is discarded and a runtime warning retains the details.
- Regression: `malformed_optional_blockmap_does_not_reject_map_geometry` uses a
  generated WAD and verifies that geometry survives an out-of-range blockmap
  linedef reference.

### 2026-11-29 — BSP-cell planes extended into non-playable void

- Observed with Doom E1M1 and Ancient Aliens MAP01.
- Symptom: generating floor and ceiling polygons from complete BSP cells
  produced enormous exterior surfaces because the BSP partitions void as well
  as playable sector space.
- Recovery: every leaf plane is reconstructed by intersecting its BSP-path
  half-planes with its explicit seg half-planes. A closed seg chain is only
  diagnostic evidence; it is not a rendering shortcut because relying on it
  drops leaves whose partition edges are implicit. Reconstruction starts
  outside the map, and a result that still touches that artificial boundary is
  rejected as unbounded. This avoids both convex-hull gap bridging and
  fixed-margin slabs.
- Limitation: a genuinely unbounded BSP leaf can still require sector topology
  beyond the leaf's own segs. Complete plane construction may eventually move
  to a sector-aware representation rather than treating BSP cells as the final
  render topology.

### 2026-11-29 — BSP clipping reordered polygon vertices

- Observed with Doom E1M1 and Ancient Aliens MAP01/MAP29.
- Symptom: particular one- and two-seg subsectors disappeared after successive
  BSP cuts, while widening the reconstruction seed produced fake slabs.
- Cause: the half-plane clipper emitted an edge intersection before the current
  inside vertex. That crossed the output boundary and later cuts collapsed it
  to zero area.
- Recovery: emit each inside vertex before its outgoing intersection, preserve
  the polygon boundary order, and cover successive cuts with a regression test.

### 2026-11-29 — Seg-chain reconstruction was mistaken for exact BSP geometry

- Trigger: the map-runtime split introduced a dedicated geometry module and
  replaced the previous convex-hull approximation with ordered subsector seg
  chains.
- Symptom: some subsectors vanished because their runs did not close; attempts
  to fill the resulting gaps with a hull or arbitrary local bounds produced
  fake floor and ceiling slabs.
- Cause: a seg run describes the explicit boundary fragments for a BSP leaf,
  not necessarily every edge of its polygon. Partition-created edges can exist
  only in the BSP tree.
- Recovery: derive the render polygon from recursive BSP-cell clipping and use
  explicit seg half-planes only as constraints. The renderer has one geometry
  source, while the command-line inspector reports integrity invariants rather
  than treating emitted triangles as a visual-correctness metric.
