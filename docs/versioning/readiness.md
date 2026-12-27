# v1.0.0 readiness

**Readiness remains unverified.** This report tracks the
[acceptance criteria](../engineering-standards.md#v100-acceptance-criteria).
The [WAD checklist](../compatibility/wad-checklist.md) covers broader ambitions.
An unchecked box alone establishes neither success nor failure.

| Area | Evidence on record | Still needed |
|---|---|---|
| Ultimate Doom, episodes 1–4 | Full campaign untested for this milestone. | Record ordinary play through every map, including secret maps, with a contributor-supplied IWAD. |
| Freedoom Phase 1 | The [map log](../compatibility/map-log.md#findings) records targeted checks and fixes. | Record play through every map on a named IWAD revision. |
| Freedoom Phase 2 | Used as a development reference. | Confirm launch and entry into play on the candidate build. Its maps also count for rendering integrity. |
| Doom shareware | Used as a development reference. Ultimate Doom covers its episode. | Confirm launch and entry into play on the candidate build. |
| Rendering integrity | Historical geometry probes cover individual defects. | Account for every source seg, subsector and other renderable geometry on every map of Ultimate Doom and Freedoom Phases 1 and 2. Check suspect views using [rendered evidence](../verification.md#the-picture). |
| Stability | [Open bugs](../TODO.md#bugs) need assessment against the campaign and reference IWADs. | Record crashes, data loss and ordinary play blockers with affected maps, reproduction steps and retest results. |
| Native builds | The [README](../../README.md#build-targets) records prior Linux and Windows x86_64 GNU builds. | Record [target checks](../verification.md#native-target-evaluation) for both on the candidate revision. |

For each result, link the run or report and identify the revision, inputs,
coverage and remaining gaps. Use the [compatibility statuses](../compatibility/status.md#status-vocabulary).
Keep confirmed blockers visible until a retest shows the fix.

## Publication

The owner decides whether and when to publish. The [next-release tasks](../TODO.md#mandatory-for-next-release)
include license notices, owner-written licensing documents and dependency updates.
Boom, historical demo synchronization and broad PWAD support may remain partial.
Describe only the verified scope of each when announcing support.

- [ ] Decide whether the [changelog size limit](changelog-policy.md#size-limit) still suits public readers.
