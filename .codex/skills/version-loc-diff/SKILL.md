---
name: version-loc-diff
description: Report the exact Git line-of-code diff between two versions, tags, commits, branches, or an older revision and the current working tree. Use when asked how many lines changed between releases or revisions, including questions such as "LOC diff from vX to vY" or "diff from vX to the current codebase."
---

# Version LOC Diff

Report a Git revision-to-revision source-line diff in the established concise
format. Use the bundled script instead of reconstructing the arithmetic.

## Run

From the repository root, run:

```sh
.codex/skills/version-loc-diff/scripts/version_loc_diff.sh <older> [<newer>]
```

`<older>` and `<newer>` accept any Git revision that resolves to a commit.
When `<newer>` is omitted, the script compares `<older>` with the current
working tree, including staged, unstaged, and untracked changes.

Examples:

```sh
.codex/skills/version-loc-diff/scripts/version_loc_diff.sh v0.0.1 v0.0.2
.codex/skills/version-loc-diff/scripts/version_loc_diff.sh v0.0.2
```

## Respond

Return the script output unchanged. Do not include uncommitted changes when
both inputs are revisions. State only a short clarification if the user needs
to know that the newer side was the current working tree.
