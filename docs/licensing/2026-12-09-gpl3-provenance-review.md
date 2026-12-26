# Licensing provenance review: GPL-3.0-only relicensing

- **Review date:** 2026-12-09
- **Redlink revision reviewed:** `a4ea82b7c2f6f66b42cdfb0665adcc38abde86ea`
- **Scope:** possible code reuse from NeuroDoom, room, and woom24
- **Reviewer:** GPT-6 Luna.

## Purpose and conclusion

Redlink changed its project license to GNU GPL version 3 only (`GPL-3.0-only`) in v0.2.0, released 2026-12-03. The
changelog records that this resolved a compatibility problem between the prior GPL-2.0-only license and Apache-2.0
dependencies. This review records a separate question raised by that change: whether Redlink contains code from the
GPL-2.0-licensed NeuroDoom, room, or woom24 projects that would make the GPL-3.0-only distribution incompatible.

**No evidence of copied code from those three repositories was found in the tracked Redlink tree or in the reachable Git
history examined.** Redlink does cite NeuroDoom and room as technical references. The overlap found by a similarity scan
was limited to short, format-driven WAD test helpers and routine wgpu API construction patterns. The checked-out Redlink
project has no Cargo dependency on any of the three repositories.

This is a reproducible repository audit record, not a formal legal opinion or proof of every contributor's past actions.
A source comparison cannot rule out heavily rewritten material, private or unavailable history, or use that left no
trace in the examined repository.

## License context

Redlink declares `GPL-3.0-only` in the workspace manifest and README. NeuroDoom declares `GPL-2.0-only`. The room
checkout carries a GPL-2.0 license file; woom24 describes itself as a room fork and says it inherits GPL-2.0. No
GPL-2.0-or-later grant was found in the checked project-level declarations.

The GNU project explains that GPLv2 is compatible with GPLv3 when the source license allows a later GPL version; a
version-2-only grant does not provide that option. Therefore, if code from one of these version-2-only projects had been
copied into Redlink as part of a combined work, Redlink could not simply relicense that material as GPL-3.0-only.
Separate permission from the relevant rights holders or another valid licensing basis would be needed. Redlink's own
relicensing changes the terms for code whose rights Redlink controls; it does not change the license on third-party
code.

## Evidence reviewed

### Repository identity and history

The comparisons used these checked-out revisions:

| Repository | Revision | License evidence |
| --- | --- | --- |
| Redlink | `a4ea82b7c2f6f66b42cdfb0665adcc38abde86ea` | `GPL-3.0-only` in `Cargo.toml` and `README.md` |
| NeuroDoom | `0a08ff471facce0a9eb54d0b1da8f123c32897cf` | `GPL-2.0-only` in `Cargo.toml` |
| room | `ef803d00f3dd5b2aad93648f65efbaa625f303a9` | root `LICENSE-GPL-2.0` |
| woom24 | `7086dc1d1a3ecda74701ce2cc2133753dd0aab20` | root `LICENSE-GPL-2.0`; README: inherits GPL-2.0 from room |

The checked-out remotes identify the projects as [NeuroDoom](https://codeberg.org/olanod/NeuroDoom),
[room](https://github.com/sunsided/room), and [woom24](https://github.com/KurvCygnus/woom24). Woom24's README identifies
it as a fork of room.

### Code and dependency comparisons

The review compared tracked Rust, C/C++, manifest, and documentation files in the current trees by content hash, then
compared reachable Git object histories in the local clones. It also checked Redlink's Cargo manifests and searched its
source and documentation for project references.

- No current tracked source file had an exact content match across Redlink and any of the three repositories.
- No exact historical source, manifest, or documentation blob was shared between Redlink and any of the three
  repositories among the objects reachable from refs present in the local clones.
- Redlink's Cargo manifests contain no dependency on NeuroDoom, room, or woom24, whether by path or Git URL.
- A lightweight Rust-token similarity scan flagged WAD-building helpers and wgpu resource and pipeline setup. Inspection
  showed that the WAD helpers encode the common 12-byte WAD header and 16-byte directory entries: Redlink builds PWAD
  fixtures, while NeuroDoom's fuzz target wraps arbitrary payloads in an IWAD. The wgpu matches are standard descriptor
  and pipeline setup sequences spread across different files. The scan found no substantial matching implementation
  block.

These comparisons are useful negative evidence, not a plagiarism detector. Exact matching cannot identify code that was
substantially changed, and token similarity can produce false positives for standard APIs and file formats.

### Recorded technical references

Redlink's [README](../../README.md#credits) names NeuroDoom as a movement-design reference and states that no code was
copied from NeuroDoom or room4doom. The [player-movement
architecture](../architecture/player-movement.md#references-and-provenance) also describes NeuroDoom's physics
decomposition as a structural reference.

Redlink's [linedef-action reference](../linedef-action-reference.md#reference-sources-and-provenance) records a
cross-check against the pinned room revision for classic action IDs and trigger distinctions. It describes room as
corroborating behavior and says the inventory is based on the pinned Doom source. That is evidence of consultation, not
of code incorporation. The Doom source and room cross-check are separately identified in that document. No direct
reference to woom24 was found in Redlink's tracked documentation or source.

The README's explicit no-code-copied sentence does not name room or woom24. The repository comparison above addresses
those projects independently; the README wording alone should not be treated as evidence about them.

## Assessment

On the evidence available at the revisions listed above, there is no identified GPL-2.0-only code from NeuroDoom, room,
or woom24 in Redlink that would conflict with Redlink's `GPL-3.0-only` declaration. The available record supports the
conclusion that these projects were consulted as references, while Redlink's checked-in implementation remains
separately structured and has no direct dependency on them.

This assessment does not establish a legal conclusion about authorship, substantial similarity, or contributor intent.
If a specific fragment is later identified as derived from one of these repositories, preserve its location and history,
identify the original rights holders and applicable license grant, and resolve that provenance before distributing the
affected work under GPL-3.0-only.

## Sources

- Redlink's [v0.2.0 changelog entry](../versioning/changelog-history.md#v020) records the relicensing and its dependency-license rationale.
- Redlink's [source and asset provenance policy](../engineering-standards.md#source-and-asset-provenance) requires
  compatible licenses and prohibits copying or translating code from incompatible sources.
- GNU Project, [A Quick Guide to GPLv3: Clarifying License
  Compatibility](https://www.gnu.org/licenses/quick-guide-gplv3.pdf#page=4).
- The repository revisions and license files listed in the table above.
