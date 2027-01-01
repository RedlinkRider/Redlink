# v1.0.0 readiness

**Readiness remains unverified.** This report tracks the
[acceptance criteria](../engineering-standards.md#v100-acceptance-criteria).
The [WAD checklist](../compatibility/wad-checklist.md) covers broader ambitions.
An unchecked box alone establishes neither success nor failure.

| Area | Evidence on record | Still needed |
|---|---|---|
| Ultimate Doom, episodes 1–4 | Full campaign untested for this milestone. | Record ordinary play through every map, including secret maps, with a contributor-supplied IWAD. |
| Freedoom Phase 1 | All 36 maps passed the headless entry check and geometry audit. The [map log](../compatibility/map-log.md#findings) records earlier findings. | Record play through every map on a named IWAD revision. |
| Freedoom Phase 2 | Local debug binary simulated MAP01 for 35 tics with player health 100. Geometry audit covered all 32 maps. | Repeat on the candidate build. |
| Doom shareware | Local debug binary simulated E1M1 for 35 tics with player health 100. | Confirm launch and entry into play on the candidate build. |
| Rendering integrity | The local debug binary's geometry audit accounted for all surfaces on Freedoom Phases 1 and 2, with no unexplained omissions. See the audit results below. | Audit Ultimate Doom and verify the candidate build. Check suspect views using [rendered evidence](../verification.md#the-picture). |
| Stability | [Open bugs](../TODO.md#bugs) need assessment against the campaign and reference IWADs. | Record crashes, data loss and ordinary play blockers with affected maps, reproduction steps and retest results. |
| Native builds | Previous builds covered Linux and Windows x86_64 GNU. Intel and Apple silicon macOS builds remain unverified. | Record [target checks](../verification.md#native-target-evaluation) for all four [supported targets](../../README.md#build-targets) on the candidate revision. |

For each result, link the run or report and identify the revision, inputs,
coverage and remaining gaps. Use the [compatibility statuses](../compatibility/status.md#status-vocabulary).
Keep confirmed blockers visible until a retest shows the fix.

## Geometry audit

The local `target/debug/redlink dev map-geometry --audit` runs covered the
following inputs. The checkout was at `5723e22d64b712c21fe546e33c0c256d354f4b83c`.
The debug executable was rebuilt at that revision for the Community Chest 4
MAP12 check before these runs.

| Input | Maps | Subsectors | Wall parts | Explained missing surfaces | Unexplained | Maps not loaded |
|---|---:|---:|---:|---:|---:|---:|
| `freedoom1.wad` (SHA-256 `7323bcc168c5a45ff10749b339960e98314740a734c30d4b9f3337001f9e703d`) | 36 | 43,949 | 105,501 | 48 | 0 | 0 |
| `freedoom2.wad` (SHA-256 `a8772e088847032510d97ba2312406a6998f21cbab44d4ff10696faa9c0ecd4b`) | 32 | 42,089 | 95,727 | 58 | 0 | 0 |
| `DOOM2.WAD` (SHA-256 `10d67824b11025ddd9198e8cfc87ca335ee6e2d3e63af4180fa9b8a471893255`) | 32 | 13,253 | 37,557 | 22 | 0 | 0 |

All three audit commands exited successfully. These are geometry accounting results.
They do not establish rendered appearance or ordinary campaign playthrough
completion. Ultimate Doom was unavailable locally for this audit.

The same binary ran `dev world-sim --iwad FILE --no-sound 35` successfully
for Freedoom Phase 2, Doom II and Doom shareware.
The shareware IWAD SHA-256 is
`1d7d43be501e67d927e415e0b8f3e29c3bf33075e859721816f652a526cac771`.
These headless entry checks do not verify graphical launch or campaign play.

The same build ran 35 tics from the player start on all 36 Freedoom Phase 1
maps. Each invocation of `dev world-sim 35 -iwad freedoom1.wad -warp ExMy`
exited successfully. All maps still need ordinary play through their exits.

## Publication

The owner decides whether and when to publish. The [next-release tasks](../TODO.md#mandatory-for-next-release)
include license notices, owner-written licensing documents and dependency updates.
Boom and broad PWAD support may remain partial.
Describe only the verified scope of each when announcing support.

- [ ] Decide whether the [changelog size limit](changelog-policy.md#size-limit) still suits public readers.
