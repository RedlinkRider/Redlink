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

### 2026-12-03 — Rounded BSP partitions exposed gaps at authored linedefs

- Observed with contributor-supplied Eternal Doom MAP01, MAP05 and MAP25,
  mounted over `freedoom2.wad` for the offscreen renderer probe.
- Symptom: line-focused views exposed uncovered pixels where the plane edge
  reconstructed from BSP partition coordinates did not meet the authored
  linedef. In the targeted probes, MAP01 linedef 1191 changed from 2048
  uncovered pixels to zero, MAP05 linedef 381 from 883 to zero, and MAP25
  linedef 2325's reverse-side view from 2389 to zero.
- Cause: node-builder split vertices are rounded, while SEG records also retain
  the authored linedef and side. Reconstructing the partition only from its
  rounded SEG/NODES geometry can shift the plane edge away from the wall.
- Recovery: use the authored linedef for line-backed SEG constraints, and
  correct a BSP partition only when a rounded SEG endpoint plus its canonical
  direction identify one carrier within the supported rounding tolerance.
  Preserve the partition's child-side orientation. Ambiguous carriers,
  unsupported coordinates and minisegs keep the original partition. Do not
  fill leaves rejected as degenerate or unbounded.
- Regression: `authored_carrier_repair_closes_the_plane_seam` demonstrates a
  generated area gap and its closure; sibling tests cover ambiguous carriers,
  minisegs, zero-length support, idempotence and partition direction.
- Scope: an offscreen wgpu probe rendered 48 Ancient Aliens MAP01 poses and
  20/43/40 Eternal Doom MAP01/MAP05/MAP25 poses at 1024×768: eight compass
  headings plus generated line, step and seam views. The adapter was Mesa
  OpenGL llvmpipe with LLVM 23.1.4. Most large residuals in the generated
  poses are outside authored sectors. Three generated MAP25 views
  (`up1577-1`, `seam4114--1`, `low3017-1`) retain 68,929, 32,460 and 12,429
  uncovered pixels; follow-up ray inspection found the sampled views on or
  near one-sided boundaries, looking out of the map. They do not establish
  in-sector holes. The selected line-focused views support only the narrow
  seam correction; broader rendered-view and gameplay coverage remain
  untested.

### 2026-11-29 — Cyclic BSP nodes overflowed the stack during scene construction

- Source: generated. Random byte mutations of the map lumps of Freedoom 0.13
  E1M1 produced `NODES` data in which a node references itself or an ancestor;
  the map assembler accepts it.
- Symptom: `build_map_scene` recursed without bound and the process aborted
  with a stack overflow, which cannot be caught as an error. The application
  only avoided it because runtime-level conversion, whose BSP validation
  rejects cycles, happened to run first.
- Recovery: plane reconstruction and near-to-far ordering traverse with an
  explicit stack and descend through each node at most once, so any node graph
  terminates within the node count and depth no longer consumes call stack.
- Regression: `cyclic_bsp_nodes_terminate_and_keep_reachable_leaves`,
  `deep_bsp_chains_do_not_exhaust_the_call_stack` and `cyclic_nodes_terminate`.
  After the change 60000 mutated copies of Freedoom E1M1, E2M2, MAP01 and
  MAP07 ran through map decoding, scene construction, runtime conversion,
  spawning and two seconds of movement without a panic or abort.

### 2026-11-29 — Runtime point lookup used the inverted BSP side

- Observed with every map of Freedoom 0.13 (`freedoom1.wad`, `freedoom2.wad`).
- Symptom: the player was resolved to an unrelated sector, so floor and
  ceiling bounds changed arbitrarily while walking and 25 of 68 maps rejected
  their player start. Probing half a unit to either side of every linedef
  midpoint returned the wrong sector for 238529 of 238619 probes.
- Cause: point lookup descended into a node's right child for points on the
  partition's left side. Geometry reconstruction used the classic orientation,
  so rendering looked correct while collision did not.
- Recovery: descend right only for points strictly on the right-hand side; a
  point on the partition belongs to the left child. The same probe now reports
  10 mismatches, which have not been examined individually.
- Regression: `point_lookup_uses_classic_bsp_sides`.

### 2026-11-29 — Subsectors whose segs reference different sectors

- Observed with Freedoom 0.13 E4M1, E4M6, E4M7, MAP07, MAP10, MAP13, MAP14
  and MAP25; one to six subsectors per map.
- Symptom: scene construction failed for the whole map.
- Interpretation: node builders emit such leaves for unclosed or
  self-referencing sectors. The original engine assigns a subsector the sector
  of its first seg and plays these maps.
- Recovery: plane construction uses the first seg with a resolvable side, the
  rule runtime-level conversion already applied, and reports the affected
  subsectors as `mixed_sector_subsectors` in the integrity report.
- Regression:
  `base_subsector_sector_uses_first_resolvable_seg_in_source_order`.

### 2026-11-29 — Repeated clip vertices made convex cells look degenerate

- Observed with Freedoom 0.13 MAP11, MAP15, MAP19, MAP20, MAP26, E3M7, E4M1
  and E4M7; ten subsectors in total.
- Symptom: a sound triangle or quad was reported as an invalid plane polygon
  and its floor and ceiling were missing.
- Cause: clipping emits a vertex lying exactly on the clip line once as an
  inside vertex and again as the crossing point, and later cuts recompute the
  same corner with rounding differences. With every corner repeated, no three
  consecutive vertices turn.
- Recovery: remove coincident consecutive vertices before validating a
  reconstructed cell. The 16 cells still rejected in the same corpus are
  single-seg leaves whose BSP cell has no area.
- Regression: `clipping_through_vertices_repeats_them_until_cleaned` and
  `repeated_vertices_do_not_invalidate_a_convex_cell`.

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
