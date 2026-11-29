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
- Recovery: the provisional scene builder now requires an explicit convex hull
  from a subsector's seg endpoints. Underdetermined leaves are skipped instead
  of being extended to the map bounds.
- Limitation: skipped leaves can leave holes. Complete plane construction still
  needs a sector-aware representation rather than treating unconstrained BSP
  cells as sector polygons.
